# Drops near-duplicate frames (cursor moves, hover glows) and tiles the distinct ones into
# contact sheets for review. Read-only on the input frames.
param(
    [string]$InDir = "$PSScriptRoot\..\docs\research\screens\raw",
    [string]$OutDir = "$PSScriptRoot\..\docs\research\screens\sheets",
    [double]$Threshold = 1.5,
    [int]$Cols = 3, [int]$Rows = 2, [int]$TileW = 960, [int]$TileH = 540
)
Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force $OutDir | Out-Null
Get-ChildItem $OutDir -Filter *.png | Remove-Item
function Get-Signature($path) {
    $img = [System.Drawing.Image]::FromFile($path)
    $small = New-Object System.Drawing.Bitmap 96, 54
    $g = [System.Drawing.Graphics]::FromImage($small); $g.DrawImage($img, 0, 0, 96, 54); $g.Dispose(); $img.Dispose()
    $sig = New-Object double[] (96 * 54)
    for ($y = 0; $y -lt 54; $y++) { for ($x = 0; $x -lt 96; $x++) { $c = $small.GetPixel($x, $y); $sig[$y * 96 + $x] = ($c.R + $c.G + $c.B) / 3.0 } }
    $small.Dispose()
    return ,$sig
}
$frames = Get-ChildItem $InDir -Filter *.png | Sort-Object Name
$kept = @(); $prev = $null
foreach ($f in $frames) {
    $sig = Get-Signature $f.FullName
    if ($null -eq $prev) { $kept += $f; $prev = $sig; continue }
    $sum = 0.0; for ($i = 0; $i -lt $sig.Length; $i++) { $sum += [math]::Abs($sig[$i] - $prev[$i]) }
    if (($sum / $sig.Length) -gt $Threshold) { $kept += $f; $prev = $sig }
}
$per = $Cols * $Rows; $sheet = 0
for ($i = 0; $i -lt $kept.Count; $i += $per) {
    $sheet++
    $bmp = New-Object System.Drawing.Bitmap ($Cols * $TileW), ($Rows * $TileH)
    $g = [System.Drawing.Graphics]::FromImage($bmp); $g.Clear([System.Drawing.Color]::Black)
    $font = New-Object System.Drawing.Font "Segoe UI", 16
    for ($j = 0; $j -lt $per -and ($i + $j) -lt $kept.Count; $j++) {
        $img = [System.Drawing.Image]::FromFile($kept[$i + $j].FullName)
        $x = ($j % $Cols) * $TileW; $y = [math]::Floor($j / $Cols) * $TileH
        $g.DrawImage($img, $x, $y, $TileW, $TileH); $img.Dispose()
        $g.DrawString($kept[$i + $j].BaseName, $font, [System.Drawing.Brushes]::Yellow, $x + 6, $y + $TileH - 30)
    }
    $g.Dispose()
    $bmp.Save((Join-Path $OutDir ("sheet-{0:D2}.png" -f $sheet)), [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
}
"frames=$($frames.Count) distinct=$($kept.Count) sheets=$sheet"
$kept | ForEach-Object { $_.Name } | Set-Content (Join-Path $OutDir "distinct.txt")
