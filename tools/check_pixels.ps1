Add-Type -AssemblyName System.Drawing
$files = @(
    'horizon-mods/waystones/assets/waystones/textures/block/waystone_base.png',
    'horizon-mods/waystones/assets/waystones/textures/block/waystone_pillar.png',
    'horizon-mods/waystones/assets/waystones/textures/block/waystone_top.png'
)
foreach ($f in $files) {
    $bmp = New-Object System.Drawing.Bitmap($f)
    $p = $bmp.GetPixel(8, 8)
    Write-Host "$f -> Alpha: $($p.A), R: $($p.R), G: $($p.G), B: $($p.B)"
}
