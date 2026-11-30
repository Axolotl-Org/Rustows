<#
.SYNOPSIS
    Restores default Windows Notepad and removes RustPad registry hooks.
#>
$ErrorActionPreference = "SilentlyContinue"

Remove-Item -Recurse -Force "HKCU:\Software\Classes\RustPad.TextFile"
Remove-ItemProperty -Path "HKCU:\Software\Classes\.txt\OpenWithProgids" -Name "RustPad.TextFile"
Remove-Item -Recurse -Force "HKCU:\Software\Classes\*\shell\EditWithRustPad"

$ifeo = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\notepad.exe"
if (Test-Path $ifeo) {
    $isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
        [Security.Principal.WindowsBuiltInRole]::Administrator
    )
    if ($isAdmin) {
        Remove-ItemProperty -Path $ifeo -Name "Debugger"
        Write-Host "Removed system-wide notepad.exe IFEO redirect." -ForegroundColor Green
    } else {
        Write-Warning "System-wide IFEO key exists. Re-run this script as Administrator to remove it."
    }
}

Write-Host "Restored Windows Notepad settings." -ForegroundColor Green
