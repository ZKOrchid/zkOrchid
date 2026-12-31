$ErrorActionPreference = 'Stop'
$destination = Join-Path $env:LOCALAPPDATA 'zkOrchid'
New-Item -ItemType Directory -Force -Path $destination | Out-Null
foreach ($file in @('libunwind.dll','zkorchid.exe')) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination $destination -Force
}
& (Join-Path $destination 'zkorchid.exe') --version
if ($LASTEXITCODE -ne 0) { throw 'zkOrchid installation check failed.' }
