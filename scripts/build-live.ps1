$ErrorActionPreference = 'Stop'
$previousTarget = $env:CARGO_TARGET_DIR
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    # GNU windres cannot preprocess resources under an unquoted path with spaces.
    $target = [IO.Directory]::CreateDirectory((Join-Path (Get-Location).Path 'src-tauri\target'))
    $env:CARGO_TARGET_DIR = (New-Object -ComObject Scripting.FileSystemObject).GetFolder($target.FullName).ShortPath
    if ($env:CARGO_TARGET_DIR.Contains(' ')) {
        $env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'BLZ\cargo-target'
    }
    # Gerekenler: Rust, wasm32-unknown-unknown hedefi, trunk ve tauri-cli (cargo install trunk tauri-cli).
    cargo test -p blz-core -p blz-ui -p blz-tools
    if ($LASTEXITCODE -ne 0) { throw 'BLZ tests failed' }
    cargo tauri build --no-bundle
    if ($LASTEXITCODE -ne 0) { throw 'BLZ build failed' }
    Get-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\blz-client.exe')
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    Pop-Location
}
