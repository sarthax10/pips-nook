# Release build of pips-nook.exe with local folder paths stripped from the binary.
# (Rust embeds source paths for error messages; on your PC those include your Windows user name.)
# Used by dev.ps1 and the release workflow. Extra arguments go to cargo.
$root = Split-Path $PSScriptRoot -Parent
$env:RUSTFLAGS = "--remap-path-prefix=$($env:USERPROFILE)=~ --remap-path-prefix=$root=pips-nook"
if ($env:CARGO_HOME) { $env:RUSTFLAGS += " --remap-path-prefix=$($env:CARGO_HOME)=cargo" }
Push-Location $root
try {
    cargo build --release -p pips-nook @args
    if ($LASTEXITCODE -ne 0) { Write-Host "Build failed. Is Pip's Nook (or its settings window) still open?" }
    exit $LASTEXITCODE
} finally {
    Pop-Location
}
