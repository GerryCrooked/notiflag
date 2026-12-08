# Removes the client from this computer. Run elevated.
[CmdletBinding()]
param([string]$Name = 'Notiflag')
$ErrorActionPreference = 'SilentlyContinue'
Get-Process -Name 'notiflag-client' | Stop-Process -Force
Start-Sleep -Milliseconds 500
Remove-ItemProperty -Path 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Run' -Name $Name
Remove-Item -Recurse -Force (Join-Path $env:ProgramFiles $Name), (Join-Path $env:ProgramData $Name)
Write-Host 'Removed.'
