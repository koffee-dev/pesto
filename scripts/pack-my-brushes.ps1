# Converts the Photoshop brushes in your Creative Cloud library cache to Pesto brushes for a private
# APK (scripts/make-checkpoint.ps1 -PersonalBrushes). Output: app/androidApp/personal-assets/brushes
# (git-ignored). These are your own licensed brushes: never commit or publish them.
param([string]$Source = "$env:APPDATA\Adobe\Creative Cloud Libraries")
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\.."
$out = Join-Path $root "app\androidApp\personal-assets\brushes"
$list = Join-Path $env:TEMP "pesto-abr-list.tsv"

# Category = the library's name from its package manifest.
$lines = foreach ($f in Get-ChildItem -Path $Source -Recurse -Filter *.abr -ErrorAction SilentlyContinue) {
    $name = "Imported"
    $manifest = Join-Path $f.Directory.Parent.FullName "manifest"
    if (Test-Path $manifest) { try { $name = (Get-Content $manifest -Raw | ConvertFrom-Json).name } catch {} }
    "$name`t$($f.FullName)"
}
if (-not $lines) { throw "no .abr files under $Source" }
[System.IO.File]::WriteAllLines($list, $lines)

if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Force $out | Out-Null
Push-Location "$root\engine"
try {
    $env:CARGO_INCREMENTAL = '0'
    $ErrorActionPreference = 'Continue'
    cargo run -q --release -p make-brushes --bin abr-pack -- $list $out 2>&1 | ForEach-Object { "$_" }
    if ($LASTEXITCODE -ne 0) { throw "abr-pack failed" }
} finally { Pop-Location }
"{0} brushes, {1:N1} MB in {2}" -f (Get-ChildItem $out -Filter *.pbrush).Count, ((Get-ChildItem $out | Measure-Object Length -Sum).Sum / 1MB), $out
