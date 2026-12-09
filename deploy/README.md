# Deployment helpers

For rolling out the Windows client with a deployment tool. Step by step:
[English](../docs/en/software-deployment.md) · [Deutsch](../docs/de/softwareverteilung.md)

- `detect-notiflag.ps1`: detection script for Intune and Configuration Manager
- `chocolatey/`: package source for your own Chocolatey repository, built with `build.ps1`

CI builds, installs, updates and removes the package on Windows with every push.
