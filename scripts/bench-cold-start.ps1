# Cold-start: awakened bench-noop (requires release-fast binary)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root "awakened\target\release-fast\awakened.exe"
if (-not (Test-Path $exe)) {
    Write-Host "Build first: cd awakened; cargo build --profile release-fast"
    exit 1
}
$sw = [System.Diagnostics.Stopwatch]::StartNew()
& $exe bench-noop | Out-Null
$sw.Stop()
Write-Host ("elapsed_ms={0}" -f $sw.ElapsedMilliseconds)
