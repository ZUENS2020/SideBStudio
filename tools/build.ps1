$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$env:CARGO_HOME = Join-Path $PWD '.cargo-cache'
New-Item -ItemType Directory -Force out | Out-Null
function Invoke-BuildStep {
    param([string]$Program,[string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed with $LASTEXITCODE" }
}
Invoke-BuildStep cargo @('build','--release','--locked','--bin','side-b')
Invoke-BuildStep cargo @('build','--release','--locked','--no-default-features','--features','gpui','--bin','gpui-player')
Invoke-BuildStep cargo @('build','--release','--locked','--no-default-features','--features','vst3-host','--bin','side-b-fx')
Invoke-BuildStep cargo @('test','--release','--locked','--lib','--bin','side-b')
Invoke-BuildStep .\tools\worker.cmd @()
Invoke-BuildStep python @('tools/python_runtime.py')
New-Item -ItemType Directory -Force target/release/scripts | Out-Null
Copy-Item sdk/scripts/* target/release/scripts/ -Force
Invoke-BuildStep python @('tools/package.py')
