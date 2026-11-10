# Compara dos capturas PNG pixel a pixel. Uso: diff.ps1 <a.png> <b.png>
param([string]$PathA, [string]$PathB)
Add-Type -AssemblyName System.Drawing
$imgA = [System.Drawing.Bitmap]::new($PathA); $imgB = [System.Drawing.Bitmap]::new($PathB)
if ($imgA.Width -ne $imgB.Width -or $imgA.Height -ne $imgB.Height) { "TAMANO DISTINTO: $($imgA.Width)x$($imgA.Height) vs $($imgB.Width)x$($imgB.Height)"; $imgA.Dispose(); $imgB.Dispose(); return }
$rect = [System.Drawing.Rectangle]::new(0, 0, $imgA.Width, $imgA.Height)
$fmt = [System.Drawing.Imaging.PixelFormat]::Format32bppArgb
$dataA = $imgA.LockBits($rect, 'ReadOnly', $fmt); $dataB = $imgB.LockBits($rect, 'ReadOnly', $fmt)
$n = [Math]::Abs($dataA.Stride) * $imgA.Height
$bytesA = New-Object byte[] $n; $bytesB = New-Object byte[] $n
[System.Runtime.InteropServices.Marshal]::Copy($dataA.Scan0, $bytesA, 0, $n); [System.Runtime.InteropServices.Marshal]::Copy($dataB.Scan0, $bytesB, 0, $n)
$imgA.UnlockBits($dataA); $imgB.UnlockBits($dataB)
$diff = 0; $big = 0; $minX = 99999; $minY = 99999; $maxX = -1; $maxY = -1; $w = $imgA.Width
for ($i = 0; $i -lt $n; $i += 4) {
    if ($bytesA[$i] -eq $bytesB[$i] -and $bytesA[$i+1] -eq $bytesB[$i+1] -and $bytesA[$i+2] -eq $bytesB[$i+2]) { continue }
    $diff++
    $d = [Math]::Max([Math]::Max([Math]::Abs($bytesA[$i] - $bytesB[$i]), [Math]::Abs($bytesA[$i+1] - $bytesB[$i+1])), [Math]::Abs($bytesA[$i+2] - $bytesB[$i+2]))
    if ($d -gt 24) { $big++; $p = $i / 4; $x = $p % $w; $y = [Math]::Floor($p / $w); if ($x -lt $minX) { $minX = $x }; if ($x -gt $maxX) { $maxX = $x }; if ($y -lt $minY) { $minY = $y }; if ($y -gt $maxY) { $maxY = $y } }
}
$total = $imgA.Width * $imgA.Height
"{0}x{1}: {2:P3} distintos; {3:P3} con diferencia visible (>24/255){4}" -f $imgA.Width, $imgA.Height, ($diff / $total), ($big / $total), $(if ($big) { " en x=$minX..$maxX, y=$minY..$maxY" } else { '' })
$imgA.Dispose(); $imgB.Dispose()
