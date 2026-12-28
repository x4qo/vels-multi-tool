$ErrorActionPreference = 'Stop'
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$sysroot = (rustc --print sysroot).Trim()
$flags = @("--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$sysroot=rust", "--remap-path-prefix=$PSScriptRoot=src")
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
cargo build --release
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'target' }
$text = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes((Join-Path $target 'release\Velstrap.exe')))
if (-not $text.Contains('VelsMultiTool native build')) { throw 'The update marker is missing, so installed copies would refuse this build.' }
foreach ($name in 'Velstrap.exe', 'VelsMultiTool.exe') {
    Copy-Item (Join-Path $target 'release\Velstrap.exe') (Join-Path $PSScriptRoot $name) -Force
}
