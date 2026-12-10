# Creates the app registration for Notiflag in YOUR Microsoft Entra tenant: read-only access to
# groups, users and devices for the server, and sign-in without a prompt for the Windows clients.
#
#   Install-Module Microsoft.Graph.Applications, Microsoft.Graph.Identity.SignIns -Scope CurrentUser   # once
#   .\New-NotiflagEntraApp.ps1 -TenantId <tenant ID> -CertificatePath .\entra-cert.cer
#
# Run it as Global Administrator or Privileged Role Administrator (it grants admin consent).
# -CertificatePath: the public certificate that scripts/setup-entra.sh wrote on the server. The
#   private key never leaves the server. Without it, upload the certificate later in the portal.
# -ServiceHealth: also grant ServiceHealth.Read.All, so Microsoft 365 service health uses this app.
# The script changes nothing outside the new app and prints the values for .env at the end.
[CmdletBinding()]
param(
  [Parameter(Mandatory)][string]$TenantId,
  [string]$CertificatePath,
  [string]$DisplayName = 'Notiflag',
  [switch]$ServiceHealth
)
$ErrorActionPreference = 'Stop'
$graphAppId = '00000003-0000-0000-c000-000000000000'
$clientScope = 'notiflag.client'
$permissions = @('GroupMember.Read.All', 'User.Read.All', 'Device.Read.All')
if ($ServiceHealth) { $permissions += 'ServiceHealth.Read.All' }

# Check every module before touching the tenant, so a missing one cannot leave a half-created app.
# New-MgOauth2PermissionGrant (admin consent for the client scope) lives in Identity.SignIns.
$modules = @('Microsoft.Graph.Applications', 'Microsoft.Graph.Identity.SignIns')
$missing = @($modules | Where-Object { -not (Get-Module -ListAvailable $_) })
if ($missing) {
  throw "Missing PowerShell module(s): $($missing -join ', '). Install with: Install-Module $($missing -join ', ') -Scope CurrentUser"
}
Import-Module $modules
Connect-MgGraph -TenantId $TenantId -NoWelcome -Scopes @(
  'Application.ReadWrite.All', 'AppRoleAssignment.ReadWrite.All', 'DelegatedPermissionGrant.ReadWrite.All')

# Never create a second app with the same name.
$existing = @(Get-MgApplication -Filter "displayName eq '$($DisplayName -replace "'", "''")'")
if ($existing) {
  throw "An app named '$DisplayName' already exists (client ID $($existing.AppId -join ', ')). Nothing was changed. Delete it under App registrations first, or pass a different -DisplayName."
}

$graph = Get-MgServicePrincipal -Filter "appId eq '$graphAppId'"
# Look up the permission IDs by name rather than trusting hard-coded GUIDs.
$roles = foreach ($name in $permissions) {
  $role = $graph.AppRoles | Where-Object { $_.Value -eq $name -and $_.AllowedMemberTypes -contains 'Application' }
  if (-not $role) { throw "Microsoft Graph has no application permission $name" }
  $role
}

$app = New-MgApplication -DisplayName $DisplayName -SignInAudience 'AzureADMyOrg' -IsFallbackPublicClient:$true `
  -RequiredResourceAccess @(@{
      ResourceAppId  = $graphAppId
      ResourceAccess = @($roles | ForEach-Object { @{ Id = $_.Id; Type = 'Role' } })
    }) `
  -Api @{
    RequestedAccessTokenVersion = 2
    Oauth2PermissionScopes      = @(@{
        Id                      = [guid]::NewGuid()
        Value                   = $clientScope
        Type                    = 'Admin'
        IsEnabled               = $true
        AdminConsentDisplayName = 'Notiflag desktop client'
        AdminConsentDescription = 'Lets the Notiflag client on Windows prove the signed-in account to your Notiflag server. Grants no access to any data.'
      })
  }
# The broker (Web Account Manager) answers to this redirect URI; the API is addressed by api://<client ID>.
Update-MgApplication -ApplicationId $app.Id -IdentifierUris @("api://$($app.AppId)") `
  -PublicClient @{ RedirectUris = @("ms-appx-web://microsoft.aad.brokerplugin/$($app.AppId)") }

if ($CertificatePath) {
  $cert = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2 (Resolve-Path $CertificatePath).Path
  Update-MgApplication -ApplicationId $app.Id -KeyCredentials @(@{
      Type = 'AsymmetricX509Cert'; Usage = 'Verify'; Key = $cert.RawData; DisplayName = 'Notiflag server'
    })
}

# Admin consent: the application permissions for the server, the client scope for all users.
$sp = New-MgServicePrincipal -AppId $app.AppId
foreach ($role in $roles) {
  New-MgServicePrincipalAppRoleAssignment -ServicePrincipalId $sp.Id -PrincipalId $sp.Id -ResourceId $graph.Id -AppRoleId $role.Id | Out-Null
}
New-MgOauth2PermissionGrant -BodyParameter @{
  ClientId = $sp.Id; ConsentType = 'AllPrincipals'; ResourceId = $sp.Id; Scope = $clientScope
} | Out-Null

Write-Host ''
Write-Host "App '$DisplayName' created. Permissions (read-only): $($permissions -join ', ')"
if (-not $CertificatePath) { Write-Host 'No certificate uploaded: add the server certificate under Certificates & secrets.' }
Write-Host 'Add to .env on the Notiflag server:'
Write-Host ''
Write-Host 'ENTRA_ENABLED=yes'
Write-Host "ENTRA_TENANT_ID=$TenantId"
Write-Host "ENTRA_CLIENT_ID=$($app.AppId)"
Write-Host ''
Write-Host "Test on an Entra-joined PC (as the signed-in user): notiflag-client.exe --entra-test $($app.AppId)"
