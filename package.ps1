# package.ps1 - build and package the Windows x64 portable zip
#   .\package.ps1
# Output: dist\goudan-music-v<version>-win64.zip (goudan-music.exe + README.md)
param(
    [string]$OutDir = (Join-Path $PSScriptRoot 'dist'),
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$cargo = Get-Content (Join-Path $PSScriptRoot 'Cargo.toml') -Raw
$m = [regex]::Match($cargo, '(?m)^version\s*=\s*"([^"]+)"')
if (-not $m.Success) { throw 'Cannot read version from Cargo.toml' }
$version = $m.Groups[1].Value

if (-not $SkipBuild) {
    & cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
}

$exe = Join-Path $PSScriptRoot 'target\release\goudan-music.exe'
if (-not (Test-Path $exe)) { throw "Release exe not found: $exe" }

$name = "goudan-music-v$version-win64"
$stage = Join-Path $OutDir $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Path $stage | Out-Null

Copy-Item $exe (Join-Path $stage 'goudan-music.exe')
Copy-Item (Join-Path $PSScriptRoot 'README.md') (Join-Path $stage 'README.md')

$zip = Join-Path $OutDir "$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip -CompressionLevel Optimal

$size = [math]::Round((Get-Item $zip).Length / 1MB, 2)
Write-Output "Packaged: $zip ($size MB)"
