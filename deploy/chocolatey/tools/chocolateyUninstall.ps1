$ErrorActionPreference = 'Stop'

# Every MSI build has its own product code, so look up the installed one.
foreach ($key in @(Get-UninstallRegistryKey -SoftwareName 'Notiflag')) {
    $packageArgs = @{
        PackageName    = $env:ChocolateyPackageName
        FileType       = 'msi'
        SilentArgs     = "$($key.PSChildName) /qn /norestart"
        File           = ''
        ValidExitCodes = @(0, 3010, 1605, 1614, 1641)
    }
    Uninstall-ChocolateyPackage @packageArgs
}
