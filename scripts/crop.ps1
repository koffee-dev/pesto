# Crops regions out of captured frames: each spec is "frame-name|x|y|w|h|out-name".
param([string[]]$Specs, [string]$InDir = "$PSScriptRoot\..\docs\research\screens\raw", [string]$OutDir = "$PSScriptRoot\..\docs\research\screens")
Add-Type -AssemblyName System.Drawing
foreach ($s in $Specs) {
    $f, $x, $y, $w, $h, $name = $s.Split('|')
    $src = Get-ChildItem $InDir -Filter "$f*.png" | Select-Object -First 1
    $img = [System.Drawing.Image]::FromFile($src.FullName)
    $bmp = New-Object System.Drawing.Bitmap ([int]$w), ([int]$h)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.DrawImage($img, (New-Object System.Drawing.Rectangle 0, 0, $w, $h), (New-Object System.Drawing.Rectangle $x, $y, $w, $h), [System.Drawing.GraphicsUnit]::Pixel)
    $g.Dispose(); $img.Dispose()
    $bmp.Save((Join-Path $OutDir "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
    "wrote $name.png"
}
