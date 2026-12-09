$ErrorActionPreference = 'Stop'
$toolsDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$params = Get-PackageParameters

# Without parameters the MSI keeps the values of an earlier installation.
$silentArgs = '/qn /norestart'
if ($params['ServerUrl']) { $silentArgs += " SERVERURL=$($params['ServerUrl'])" }
if ($params['ClientToken']) { $silentArgs += " CLIENTTOKEN=$($params['ClientToken'])" }

$packageArgs = @{
    PackageName    = $env:ChocolateyPackageName
    FileType       = 'msi'
    File64         = Join-Path $toolsDir 'Notiflag.msi'
    SilentArgs     = $silentArgs
    ValidExitCodes = @(0, 3010, 1641)
}
Install-ChocolateyInstallPackage @packageArgs
