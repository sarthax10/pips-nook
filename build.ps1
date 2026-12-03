# Release build with your folder paths stripped from the exe (Rust otherwise embeds source paths,
# which include your Windows user name). Used by dev.ps1 and the release workflow.
$env:RUSTFLAGS = "--remap-path-prefix=$($env:USERPROFILE)=~ --remap-path-prefix=$PSScriptRoot=windowsill"
if ($env:CARGO_HOME) { $env:RUSTFLAGS += " --remap-path-prefix=$($env:CARGO_HOME)=cargo" }
Push-Location $PSScriptRoot
cargo build --release @args
$code = $LASTEXITCODE
Pop-Location
exit $code
