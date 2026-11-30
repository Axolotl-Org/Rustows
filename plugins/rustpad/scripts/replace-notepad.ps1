<#
.SYNOPSIS
    Installs RustPad and optionally replaces Windows Notepad.
.PARAMETER SystemWide
    Also intercepts notepad.exe via Image File Execution Options (requires Administrator).
#>
param(
    [switch]$SystemWide
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$srcExe = Join-Path $repoRoot "target\release\rustpad.exe"

if (-not (Test-Path $srcExe)) {
    Write-Host "Release binary not found. Building rustpad..." -ForegroundColor Cyan
    Push-Location $repoRoot
    cargo build --release
    Pop-Location
}

$installDir = Join-Path $env:LOCALAPPDATA "RustPad"
$destExe = Join-Path $installDir "rustpad.exe"
New-Item -ItemType Directory -Force -Path $installDir | Out-Null
Copy-Item -Force $srcExe $destExe

# Register RustPad as a user-level handler for .txt and "Open with RustPad"
$progId = "HKCU:\Software\Classes\RustPad.TextFile"
New-Item -Force -Path "$progId\DefaultIcon" | Out-Null
New-Item -Force -Path "$progId\shell\open\command" | Out-Null
Set-ItemProperty -Path $progId -Name "(Default)" -Value "Text Document (RustPad)"
Set-ItemProperty -Path "$progId\DefaultIcon" -Name "(Default)" -Value "`"$destExe`",0"
Set-ItemProperty -Path "$progId\shell\open\command" -Name "(Default)" -Value "`"$destExe`" `"%1`""

New-Item -Force -Path "HKCU:\Software\Classes\.txt\OpenWithProgids" | Out-Null
Set-ItemProperty -Path "HKCU:\Software\Classes\.txt\OpenWithProgids" -Name "RustPad.TextFile" -Value ""

# Add "Edit with RustPad" to right-click context menu for all files
$ctxKey = "HKCU:\Software\Classes\*\shell\EditWithRustPad"
New-Item -Force -Path "$ctxKey\command" | Out-Null
Set-ItemProperty -Path $ctxKey -Name "(Default)" -Value "Edit with RustPad"
Set-ItemProperty -Path $ctxKey -Name "Icon" -Value "`"$destExe`",0"
Set-ItemProperty -Path "$ctxKey\command" -Name "(Default)" -Value "`"$destExe`" `"%1`""

Write-Host "Installed RustPad to $destExe" -ForegroundColor Green
Write-Host "Added 'Edit with RustPad' context menu and .txt ProgID." -ForegroundColor Green

if ($SystemWide) {
    $isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
        [Security.Principal.WindowsBuiltInRole]::Administrator
    )
    if (-not $isAdmin) {
        Write-Error "-SystemWide requires running PowerShell as Administrator."
        exit 1
    }

    $ifeo = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\notepad.exe"
    New-Item -Force -Path $ifeo | Out-Null
    Set-ItemProperty -Path $ifeo -Name "Debugger" -Value "`"$destExe`""
    Set-ItemProperty -Path $ifeo -Name "UseFilter" -Value 0 -Type DWord
    Write-Host "Replaced system notepad.exe via IFEO. Run scripts\restore-notepad.ps1 to revert." -ForegroundColor Green
} else {
    Write-Host "Tip: Run with -SystemWide (as Administrator) to redirect all notepad.exe launches to RustPad." -ForegroundColor Yellow
}
