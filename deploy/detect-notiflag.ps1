# Detection script for Intune (Win32 app) and Configuration Manager.
# Prints a line if Notiflag is installed in at least $MinimumVersion, otherwise prints nothing.
# Both tools read it that way: exit code 0 with output = installed, without output = not installed.
#
# Set the version of the MSI you deploy here (see "Find the version" in the docs). It is not the release
# number of the server.
param([version]$MinimumVersion = '0.0.0')

$root = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall'
foreach ($key in Get-ChildItem $root -ErrorAction SilentlyContinue) {
    if ($key.GetValue('DisplayName') -ne 'Notiflag') { continue }
    $installed = $key.GetValue('DisplayVersion') -as [version]
    if ($installed -and $installed -ge $MinimumVersion) {
        Write-Output "Notiflag $installed"
        break
    }
}
exit 0
