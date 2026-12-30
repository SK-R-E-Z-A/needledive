$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $env:CARGO_HOME = Join-Path $PSScriptRoot '.cargo-home'
    cargo run --locked -- @args
    exit $LASTEXITCODE
} finally {
    Pop-Location
}
