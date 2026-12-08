# Builds the Chocolatey package from your Notiflag.msi (web UI: Computers). Run on Windows with Chocolatey:
#
#   .\build.ps1 -Msi C:\Temp\Notiflag.msi
#
# The package contains neither server address nor token. Its version is the version of the MSI.
param(
    [Parameter(Mandatory)][string]$Msi,
    [string]$OutputDirectory = (Get-Location).Path
)
$ErrorActionPreference = 'Stop'

$Msi = (Resolve-Path $Msi).Path
$installer = New-Object -ComObject WindowsInstaller.Installer
$database = $installer.OpenDatabase($Msi, 0)
$view = $database.OpenView("SELECT ``Value`` FROM ``Property`` WHERE ``Property`` = 'ProductVersion'")
$view.Execute()
$version = $view.Fetch().StringData(1)
$view.Close()

Copy-Item $Msi (Join-Path $PSScriptRoot 'tools\Notiflag.msi') -Force
choco pack (Join-Path $PSScriptRoot 'notiflag-client.nuspec') --version $version --output-directory $OutputDirectory
if ($LASTEXITCODE -ne 0) { throw "choco pack failed ($LASTEXITCODE)" }
Write-Output "notiflag-client $version"
