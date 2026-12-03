# Quit a running Pip's Nook, rebuild it, and start the new build.
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root 'target\release\pips-nook.exe'
if (Test-Path $exe) {
    & $exe quit
    Start-Sleep -Milliseconds 800
}
& (Join-Path $PSScriptRoot 'build.ps1')
if ($LASTEXITCODE -eq 0) { Start-Process $exe } else { Write-Host 'Build failed; not restarted.' }
