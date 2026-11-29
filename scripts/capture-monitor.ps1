# Captures a screen region every few seconds, keeping only frames that changed.
# Read-only screen capture used to collect Fresco reference screenshots.
param(
    [int]$X = 1920, [int]$Y = 0, [int]$Width = 1920, [int]$Height = 1080,
    [int]$IntervalMs = 2000, [int]$DurationSec = 600,
    [string]$OutDir = "$PSScriptRoot\..\docs\research\screens\raw"
)
Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force $OutDir | Out-Null
$md5 = [System.Security.Cryptography.MD5]::Create()
$last = ""
$saved = 0
$end = (Get-Date).AddSeconds($DurationSec)
while ((Get-Date) -lt $end) {
    $bmp = New-Object System.Drawing.Bitmap $Width, $Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($X, $Y, 0, 0, $bmp.Size)
    $g.Dispose()
    $rect = New-Object System.Drawing.Rectangle 0, 0, $Width, $Height
    $data = $bmp.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppRgb)
    $bytes = New-Object byte[] ($data.Stride * $Height)
    [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)
    $bmp.UnlockBits($data)
    $hash = [BitConverter]::ToString($md5.ComputeHash($bytes))
    if ($hash -ne $last) {
        $saved++
        $bmp.Save((Join-Path $OutDir ("frame-{0:D3}-{1:HHmmss}.png" -f $saved, (Get-Date))), [System.Drawing.Imaging.ImageFormat]::Png)
        $last = $hash
    }
    $bmp.Dispose()
    Start-Sleep -Milliseconds $IntervalMs
}
"captured $saved changed frames into $OutDir"
