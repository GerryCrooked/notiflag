# Creates the app registration for Notiflag in YOUR Microsoft Entra tenant:
# - for the server: read-only application access to groups and users
#   (GroupMember.Read.All, User.Read.All);
# - for the Windows clients: sign-in without a prompt. The app offers the scope notiflag.client, and
#   the clients may sign the user in through Microsoft Graph with openid, profile, offline_access and
#   User.Read. Windows asks for these sign-in basics with every token; the client reads no data with
#   them, it only sends its token to your Notiflag server.
# Admin consent is granted for all of it, for all users of the tenant.
#
#   Install-Module Microsoft.Graph.Applications, Microsoft.Graph.Identity.SignIns -Scope CurrentUser   # once
#   Unblock-File .\New-NotiflagEntraApp.ps1                                                             # if downloaded
#   .\New-NotiflagEntraApp.ps1 -TenantId <tenant ID> -CertificatePath .\entra-cert.cer
#
# Run it as Global Administrator or Privileged Role Administrator (it grants admin consent), in a
# normal PowerShell window: no elevated shell is needed. Under the usual execution policy
# RemoteSigned, Unblock-File is enough. "Set-ExecutionPolicy -Scope Process Bypass" does not help
# where a group policy sets the policy.
#
# -CertificatePath: the public certificate that scripts/setup-entra.sh wrote on the server. The
#   private key never leaves the server. Without it, upload the certificate later in the portal.
# -ServiceHealth: also grant ServiceHealth.Read.All, so Microsoft 365 service health uses this app.
# -ClientId: finish or update an app that exists already (after an aborted run, or to add what a
#   newer version of this script sets up). Every step checks first and only adds what is missing;
#   nothing is removed.
# The script changes nothing outside this app and prints the values for .env at the end.
[CmdletBinding()]
param(
  [Parameter(Mandatory)][string]$TenantId,
  [string]$CertificatePath,
  [string]$DisplayName = 'Notiflag',
  [string]$ClientId,
  [switch]$ServiceHealth
)
$ErrorActionPreference = 'Stop'
$graphAppId = '00000003-0000-0000-c000-000000000000'
$clientScope = 'notiflag.client'
# Device.Read.All is no longer needed (Notiflag has no device groups). Apps created by an earlier
# version keep it; remove it under API permissions if you like, this script never removes anything.
$permissions = @('GroupMember.Read.All', 'User.Read.All')
if ($ServiceHealth) { $permissions += 'ServiceHealth.Read.All' }
# Delegated, for the clients' sign-in: Web Account Manager always adds openid, profile and offline_access.
$signIn = @('openid', 'profile', 'offline_access', 'User.Read')

# Check every module and input before touching the tenant.
# New-MgOauth2PermissionGrant (admin consent for delegated scopes) lives in Identity.SignIns.
$modules = @('Microsoft.Graph.Applications', 'Microsoft.Graph.Identity.SignIns')
$missing = @($modules | Where-Object { -not (Get-Module -ListAvailable $_) })
if ($missing) {
  throw "Missing PowerShell module(s): $($missing -join ', '). Install with: Install-Module $($missing -join ', ') -Scope CurrentUser"
}
$cert = $null
if ($CertificatePath) {
  $cert = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2 (Resolve-Path $CertificatePath).Path
}

# Adds a permission to the list of configured permissions unless it is there already.
function Add-Access($access, [string]$resourceAppId, [string]$id, [string]$type) {
  $entry = $access | Where-Object { $_.ResourceAppId -eq $resourceAppId } | Select-Object -First 1
  if (-not $entry) {
    $entry = @{ ResourceAppId = $resourceAppId; ResourceAccess = [System.Collections.Generic.List[hashtable]]::new() }
    $access.Add($entry)
  }
  if (-not ($entry.ResourceAccess | Where-Object { $_.Id -eq $id -and $_.Type -eq $type })) {
    $entry.ResourceAccess.Add(@{ Id = $id; Type = $type })
  }
}

# Admin consent for delegated scopes, for all users: adds missing scopes to the grant, removes nothing.
function Grant-Delegated([string]$clientSpId, [string]$resourceSpId, [string[]]$scopes) {
  $grant = Get-MgOauth2PermissionGrant -Filter "clientId eq '$clientSpId' and resourceId eq '$resourceSpId' and consentType eq 'AllPrincipals'" |
    Select-Object -First 1
  if (-not $grant) {
    New-MgOauth2PermissionGrant -BodyParameter @{
      ClientId = $clientSpId; ConsentType = 'AllPrincipals'; ResourceId = $resourceSpId; Scope = ($scopes -join ' ')
    } | Out-Null
    return
  }
  $have = @($grant.Scope -split ' ' | Where-Object { $_ })
  $add = @($scopes | Where-Object { $have -notcontains $_ })
  if ($add) { Update-MgOauth2PermissionGrant -OAuth2PermissionGrantId $grant.Id -Scope (($have + $add) -join ' ') }
}

Import-Module $modules
Connect-MgGraph -TenantId $TenantId -NoWelcome -Scopes @(
  'Application.ReadWrite.All', 'AppRoleAssignment.ReadWrite.All', 'DelegatedPermissionGrant.ReadWrite.All')

$graph = Get-MgServicePrincipal -Filter "appId eq '$graphAppId'"
# Look up the permission IDs by name rather than trusting hard-coded GUIDs.
$roles = foreach ($name in $permissions) {
  $role = $graph.AppRoles | Where-Object { $_.Value -eq $name -and $_.AllowedMemberTypes -contains 'Application' }
  if (-not $role) { throw "Microsoft Graph has no application permission $name" }
  $role
}
$signInScopes = foreach ($name in $signIn) {
  $scope = $graph.Oauth2PermissionScopes | Where-Object { $_.Value -eq $name }
  if (-not $scope) { throw "Microsoft Graph has no delegated permission $name" }
  $scope
}

$done = [System.Collections.Generic.List[string]]::new()
$app = $null
try {
  # 1. The app itself: new, or the one named by -ClientId. Never a second app with the same name.
  if ($ClientId) {
    $app = Get-MgApplication -Filter "appId eq '$ClientId'"
    if (-not $app) { throw "No app with client ID $ClientId in this tenant." }
    Write-Host "Using the existing app '$($app.DisplayName)', client ID $($app.AppId)"
  } else {
    $existing = @(Get-MgApplication -Filter "displayName eq '$($DisplayName -replace "'", "''")'")
    if ($existing) {
      throw "An app named '$DisplayName' already exists (client ID $($existing.AppId -join ', ')). Nothing was changed. To finish or update it, run again with -ClientId $($existing[0].AppId); or delete it under App registrations, or pass a different -DisplayName."
    }
    $app = New-MgApplication -DisplayName $DisplayName -SignInAudience 'AzureADMyOrg'
    Write-Host "App created, client ID $($app.AppId)"
  }
  $done.Add('app')

  # 2. The client scope, the identifier URI and the broker redirect. Keep the ID of a scope that
  #    exists already: an enabled scope cannot be replaced by one with a new ID.
  $scopeId = "$(($app.Api.Oauth2PermissionScopes | Where-Object { $_.Value -eq $clientScope }).Id)"
  if (-not $scopeId) { $scopeId = "$([guid]::NewGuid())" }
  $redirect = "ms-appx-web://microsoft.aad.brokerplugin/$($app.AppId)"
  $redirects = [string[]]@(@($app.PublicClient.RedirectUris | Where-Object { $_ }) + $redirect | Select-Object -Unique)
  $uris = [string[]]@(@($app.IdentifierUris | Where-Object { $_ }) + "api://$($app.AppId)" | Select-Object -Unique)
  # The broker (Web Account Manager) answers to the redirect URI; the API is addressed by api://<client ID>.
  Update-MgApplication -ApplicationId $app.Id -IsFallbackPublicClient:$true `
    -IdentifierUris $uris -PublicClient @{ RedirectUris = $redirects } `
    -Api @{
      RequestedAccessTokenVersion = 2
      Oauth2PermissionScopes      = @(@{
          Id                      = $scopeId
          Value                   = $clientScope
          Type                    = 'Admin'
          IsEnabled               = $true
          AdminConsentDisplayName = 'Notiflag desktop client'
          AdminConsentDescription = 'Lets the Notiflag client on Windows prove the signed-in account to your Notiflag server. Grants no access to any data.'
        })
    }
  $done.Add("scope $clientScope and redirect")

  # 3. Configured permissions, after step 2 because the app's own scope must exist first: Graph
  #    application permissions for the server, Graph sign-in and notiflag.client for the clients.
  #    Listed here, "Grant admin consent" in the portal keeps them instead of dropping them.
  $access = [System.Collections.Generic.List[hashtable]]::new()
  foreach ($resource in $app.RequiredResourceAccess) {
    foreach ($item in $resource.ResourceAccess) { Add-Access $access $resource.ResourceAppId "$($item.Id)" $item.Type }
  }
  foreach ($role in $roles) { Add-Access $access $graphAppId "$($role.Id)" 'Role' }
  foreach ($scope in $signInScopes) { Add-Access $access $graphAppId "$($scope.Id)" 'Scope' }
  Add-Access $access $app.AppId $scopeId 'Scope'
  $required = @($access | ForEach-Object { @{ ResourceAppId = $_.ResourceAppId; ResourceAccess = @($_.ResourceAccess) } })
  Update-MgApplication -ApplicationId $app.Id -RequiredResourceAccess $required
  $done.Add('configured permissions')

  # 4. The server certificate. Only into an app that has none yet: replacing the list would drop
  #    certificates added elsewhere.
  if ($cert) {
    $keys = @((Get-MgApplication -ApplicationId $app.Id -Property keyCredentials).KeyCredentials)
    if ($keys | Where-Object { $_.CustomKeyIdentifier -and [Convert]::ToBase64String($_.CustomKeyIdentifier) -eq [Convert]::ToBase64String($cert.GetCertHash()) }) {
      Write-Host 'Certificate is uploaded already.'
    } elseif ($keys) {
      Write-Warning 'The app has another certificate already. Upload this one under Certificates & secrets.'
    } else {
      Update-MgApplication -ApplicationId $app.Id -KeyCredentials @(@{
          Type = 'AsymmetricX509Cert'; Usage = 'Verify'; Key = $cert.RawData; DisplayName = 'Notiflag server'
        })
    }
    $done.Add('certificate')
  }

  # 5. Admin consent: the application permissions for the server; for all users, the client scope
  #    and the Graph sign-in scopes.
  $sp = Get-MgServicePrincipal -Filter "appId eq '$($app.AppId)'"
  if (-not $sp) { $sp = New-MgServicePrincipal -AppId $app.AppId }
  $done.Add('service principal')
  $granted = @(Get-MgServicePrincipalAppRoleAssignment -ServicePrincipalId $sp.Id -All |
      Where-Object { $_.ResourceId -eq $graph.Id } | ForEach-Object { $_.AppRoleId })
  foreach ($role in $roles) {
    if ($granted -notcontains $role.Id) {
      New-MgServicePrincipalAppRoleAssignment -ServicePrincipalId $sp.Id -PrincipalId $sp.Id -ResourceId $graph.Id -AppRoleId $role.Id | Out-Null
    }
  }
  $done.Add('admin consent for ' + ($permissions -join ', '))
  Grant-Delegated $sp.Id $sp.Id @($clientScope)
  $done.Add("admin consent for $clientScope")
  Grant-Delegated $sp.Id $graph.Id $signIn
  $done.Add('admin consent for Graph sign-in (' + ($signIn -join ', ') + ')')
} catch {
  Write-Host ''
  Write-Host "Stopped: $($_.Exception.Message)" -ForegroundColor Red
  if ($done.Count) { Write-Host "Done before that: $($done -join '; ')" }
  if ($app) {
    Write-Host 'Fix the cause, then finish the same app with:'
    Write-Host "  .\New-NotiflagEntraApp.ps1 -TenantId $TenantId -ClientId $($app.AppId)$(if ($CertificatePath) { " -CertificatePath $CertificatePath" })$(if ($ServiceHealth) { ' -ServiceHealth' })"
  }
  throw
}

Write-Host ''
Write-Host "Done: $($done -join '; ')"
Write-Host "App '$($app.DisplayName)' is ready. Server (read-only): $($permissions -join ', '). Clients (sign-in only): $clientScope, $($signIn -join ', ')."
if (-not $cert) { Write-Host 'No certificate uploaded: add the server certificate under Certificates & secrets.' }
Write-Host 'Add to .env on the Notiflag server:'
Write-Host ''
Write-Host 'ENTRA_ENABLED=yes'
Write-Host "ENTRA_TENANT_ID=$TenantId"
Write-Host "ENTRA_CLIENT_ID=$($app.AppId)"
Write-Host ''
Write-Host "Test on an Entra-joined PC (as the signed-in user): notiflag-client.exe --entra-test $($app.AppId)"
