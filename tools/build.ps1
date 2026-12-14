param([switch]$WithoutSandbox, [switch]$SkipTests)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
if (-not $env:CARGO_HOME -and (Test-Path -LiteralPath '.cargo-cache')) {
    $env:CARGO_HOME = Join-Path $PWD '.cargo-cache'
}
New-Item -ItemType Directory -Force out | Out-Null
function Invoke-BuildStep {
    param([string]$Program,[string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed with $LASTEXITCODE" }
}
$extra = @()
if ($WithoutSandbox) {
    $extra = @('--without-sandbox')
} else {
    Invoke-BuildStep cargo @('build','--release','--locked','-p','side-b-studio','--features','vst3-host','--bin','side-b-fx')
    Invoke-BuildStep .\tools\worker.cmd @()
    Invoke-BuildStep python @('tools/python_runtime.py')
}
if (-not $SkipTests) {
    Invoke-BuildStep cargo @('test','--workspace','--release','--locked')
    if (-not $WithoutSandbox) { Invoke-BuildStep python @('tools/isolation.py') }
}
Invoke-BuildStep cargo @('build','--workspace','--release','--locked','--bins')
if (-not $SkipTests) {
    Invoke-BuildStep python (@('tools/package_tests.py') + $extra)
}
Invoke-BuildStep python (@('tools/package.py') + $extra)
