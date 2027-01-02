# Installs, upgrades and uninstalls md-paste, checking each step.
# For CI: it changes the current user's md-paste installation.
$ErrorActionPreference = 'Stop'
$setup = (Get-Item "$PSScriptRoot\..\dist\md-paste-*-setup.exe").FullName
$portable = (Get-Item "$PSScriptRoot\..\dist\md-paste-*-portable.exe").FullName
$app = "$env:LOCALAPPDATA\Programs\md-paste"
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\md-paste.lnk"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

function Check($what, $ok) {
    if (-not $ok) { throw "FAILED: $what" }
    Write-Host "ok: $what"
}
function Invoke-Setup($file, $arguments) {
    $p = Start-Process $file -ArgumentList $arguments -PassThru
    if (-not $p.WaitForExit(60000)) { throw "$file timed out" }
    Check "$(Split-Path $file -Leaf) exit code" ($p.ExitCode -eq 0)
}
function Startup-Entry { (Get-ItemProperty $run -ErrorAction SilentlyContinue).'md-paste' }
function Running { @(Get-Process md-paste -ErrorAction SilentlyContinue).Count }

$silent = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'

$copy = Start-Process $portable -PassThru
Start-Sleep 5
Check 'portable copy runs' (-not $copy.HasExited)

Invoke-Setup $setup $silent
Check 'install stops the portable copy' ($copy.WaitForExit(5000))
Check 'exe installed' (Test-Path "$app\md-paste.exe")
Check 'Start menu entry' (Test-Path $link)
Check 'starts at sign-in' ((Startup-Entry) -eq "`"$app\md-paste.exe`"")

Start-Process "$app\md-paste.exe"
Start-Sleep 5
Check 'app keeps running' ((Running) -eq 1)

# As if the user had turned off "Start at login" in the tray.
Remove-ItemProperty $run -Name 'md-paste'
Invoke-Setup $setup $silent
Check 'upgrade stops the running app' ((Running) -eq 0)
Check 'upgrade keeps start at login off' ($null -eq (Startup-Entry))

Start-Process "$app\md-paste.exe"
Set-ItemProperty $run -Name 'md-paste' -Value "`"$app\md-paste.exe`""
Start-Sleep 3
Invoke-Setup "$app\unins000.exe" $silent
# The uninstaller finishes in a copy of itself, so allow a moment.
for ($i = 0; $i -lt 20 -and (Test-Path "$app\md-paste.exe"); $i++) { Start-Sleep 1 }
Check 'uninstall stops the app' ((Running) -eq 0)
Check 'uninstall removes the exe' (-not (Test-Path "$app\md-paste.exe"))
Check 'uninstall removes the Start menu entry' (-not (Test-Path $link))
Check 'uninstall removes the startup entry' ($null -eq (Startup-Entry))
