# Quit a running Windowsill, rebuild, start the new build. Run from a normal terminal.
$exe = Join-Path $PSScriptRoot 'target\release\windowsill.exe'
if (Test-Path $exe) { & $exe quit; Start-Sleep -Milliseconds 800 }
& (Join-Path $PSScriptRoot 'build.ps1')
if ($LASTEXITCODE -eq 0) { Start-Process $exe } else { Write-Host 'Build failed; not restarted.' }
