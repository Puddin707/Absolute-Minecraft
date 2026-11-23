Add-Type -AssemblyName System.Drawing

function Generate-Texture($filePath, $art, $palette) {
    $dir = [System.IO.Path]::GetDirectoryName($filePath)
    if (-not (Test-Path $dir)) {
        [System.IO.Directory]::CreateDirectory($dir) | Out-Null
    }
    
    $bmp = New-Object System.Drawing.Bitmap 16, 16
    for ($y = 0; $y -lt 16; $y++) {
        $row = $art[$y]
        for ($x = 0; $x -lt 16; $x++) {
            $ch = $row[$x]
            $color = $palette[$ch]
            if ($null -eq $color) {
                $color = [System.Drawing.Color]::FromArgb(0, 0, 0, 0)
            }
            $bmp.SetPixel($x, $y, $color)
        }
    }
    $bmp.Save($filePath, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    Write-Host "Generated: $filePath"
}

# Base directories
$base = ".local/horizon-client/26.3/assets/minecraft"

# 1. Warp Scroll Palette & Art
$scrollPal = @{
    'D' = [System.Drawing.Color]::FromArgb(255, 112, 92, 60)
    'L' = [System.Drawing.Color]::FromArgb(255, 226, 214, 178)
    'H' = [System.Drawing.Color]::FromArgb(255, 245, 238, 215)
    'M' = [System.Drawing.Color]::FromArgb(255, 180, 160, 120)
    'R' = [System.Drawing.Color]::FromArgb(255, 150, 40, 210)
    'B' = [System.Drawing.Color]::FromArgb(255, 85, 20, 130)
    'G' = [System.Drawing.Color]::FromArgb(255, 0, 240, 220)
    'W' = [System.Drawing.Color]::FromArgb(255, 210, 255, 255)
}
$scrollArt = @(
    "................",
    "......DDDD......",
    ".....DLLLLD.....",
    "....DLLHLLLD....",
    "....DLHLRLLD....",
    "...DLLLRRLLLD...",
    "...DLHBRRMLLD...",
    "...DLBGGGGBLL...",
    "...DLBGGGGBLD...",
    "...DLLBRRMBLD...",
    "...DLLLRRLLLD...",
    "....DLHLLLLD....",
    "....DLLHLLLD....",
    ".....DLLLLD.....",
    "......DDDD......",
    "................"
)

# 2. Warp Stone Palette & Art
$stonePal = @{
    'D' = [System.Drawing.Color]::FromArgb(255, 24, 18, 36)
    'M' = [System.Drawing.Color]::FromArgb(255, 45, 34, 66)
    'H' = [System.Drawing.Color]::FromArgb(255, 75, 60, 105)
    'P' = [System.Drawing.Color]::FromArgb(255, 110, 20, 150)
    'V' = [System.Drawing.Color]::FromArgb(255, 175, 45, 215)
    'C' = [System.Drawing.Color]::FromArgb(255, 0, 215, 215)
    'W' = [System.Drawing.Color]::FromArgb(255, 180, 255, 255)
}
$stoneArt = @(
    "......DDDD......",
    "....DDMMMMDD....",
    "...DMHPPPPMMD...",
    "..DMPPPVVPPMD...",
    ".DMPPVVCCVPMD...",
    ".DMPVVCCCVPPMD..",
    "DMPVVCCCCCVPMD..",
    "DMPVCCWWCCVPMD..",
    "DMPVCCWWCCVPMD..",
    "DMPVVCCCCCVPMD..",
    ".DMPVVCCCVPPMD..",
    ".DMPPVVCCVPMD...",
    "..DMPPPVVPPMD...",
    "...DMMPPPMMD....",
    "....DDMMMMDD....",
    "......DDDD......"
)

# 3. Waystone Side Palette & Art
$waystoneSidePal = @{
    'D' = [System.Drawing.Color]::FromArgb(255, 38, 40, 48)
    'M' = [System.Drawing.Color]::FromArgb(255, 56, 58, 68)
    'L' = [System.Drawing.Color]::FromArgb(255, 80, 84, 98)
    'H' = [System.Drawing.Color]::FromArgb(255, 110, 115, 130)
    'R' = [System.Drawing.Color]::FromArgb(255, 0, 210, 215)
    'W' = [System.Drawing.Color]::FromArgb(255, 180, 255, 255)
}
$waystoneSideArt = @(
    "HHHHHHHHHHHHHHHH",
    "HLLLLLLLLLLLLLLD",
    "DMMMMMMMMMMMMMMD",
    "DDDDDDDDDDDDDDDD",
    "MMMDDDDDDDDDDMMM",
    "MLMDMMMMMMMMDMLD",
    "MLMDMMRRMMMMDMLD",
    "MLMDMRWWMRMMDMLD",
    "MLMDMMRRMMMMDMLD",
    "MLMDMMMMRRMMDMLD",
    "MLMDMMMRWWMMDMLD",
    "MLMDMMMMRRMMDMLD",
    "MLMDMMMMMMMMDMLD",
    "DDDDDDDDDDDDDDDD",
    "HLLLLLLLLLLLLLLD",
    "DDDDDDDDDDDDDDDD"
)

# 4. Waystone Top Palette & Art
$waystoneTopPal = @{
    'D' = [System.Drawing.Color]::FromArgb(255, 38, 40, 48)
    'M' = [System.Drawing.Color]::FromArgb(255, 56, 58, 68)
    'L' = [System.Drawing.Color]::FromArgb(255, 80, 84, 98)
    'H' = [System.Drawing.Color]::FromArgb(255, 110, 115, 130)
    'R' = [System.Drawing.Color]::FromArgb(255, 0, 210, 215)
    'W' = [System.Drawing.Color]::FromArgb(255, 180, 255, 255)
}
$waystoneTopArt = @(
    "DDDDDDDDDDDDDDDD",
    "DHHHHHHHHHHHHHHD",
    "DHLLLLLLLLLLLLHD",
    "DHLMMMMMMMMMMLLD",
    "DHLMDDDDDDDDMLLD",
    "DHLMDMRRRRMDMLLD",
    "DHLMDMRWWMMDMLLD",
    "DHLMDMRWWMMDMLLD",
    "DHLMDMRRRRMDMLLD",
    "DHLMDDDDDDDDMLLD",
    "DHLMMMMMMMMMMLLD",
    "DHLLLLLLLLLLLLHD",
    "DHHHHHHHHHHHHHHD",
    "DDDDDDDDDDDDDDDD",
    "DDDDDDDDDDDDDDDD",
    "DDDDDDDDDDDDDDDD"
)

# Output paths
Generate-Texture "$base/textures/item/warp_scroll.png" $scrollArt $scrollPal
Generate-Texture "$base/textures/item/warp_stone.png" $stoneArt $stonePal
Generate-Texture "$base/textures/item/waystone.png" $stoneArt $stonePal

Generate-Texture "$base/textures/block/waystone.png" $waystoneSideArt $waystoneSidePal
Generate-Texture "$base/textures/block/waystone_top.png" $waystoneTopArt $waystoneTopPal
Generate-Texture "$base/textures/block/waystone_active.png" $waystoneSideArt $waystoneSidePal
Generate-Texture "$base/textures/block/waystone_runes.png" $waystoneTopArt $waystoneTopPal

# CIT textures
Generate-Texture "$base/optifine/cit/waystones/warp_scroll.png" $scrollArt $scrollPal
Generate-Texture "$base/optifine/cit/waystones/warp_stone.png" $stoneArt $stonePal
Generate-Texture "$base/optifine/cit/waystones/waystone.png" $stoneArt $stonePal

# CIT properties
$citDir = "$base/optifine/cit/waystones"
Set-Content -Path "$citDir/warp_scroll.properties" -Value "type=item`nitems=minecraft:paper`nnbt.display.Name=ipattern:*Warp Scroll*`ntexture=warp_scroll.png`n"
Set-Content -Path "$citDir/warp_stone.properties" -Value "type=item`nitems=minecraft:ender_eye`nnbt.display.Name=ipattern:*Warp Stone*`ntexture=warp_stone.png`n"
Set-Content -Path "$citDir/waystone.properties" -Value "type=item`nitems=minecraft:lodestone`nnbt.display.Name=ipattern:*Waystone*`ntexture=waystone.png`n"

# Item & Block JSON models
$modelsItem = "$base/models/item"
if (-not (Test-Path $modelsItem)) { [System.IO.Directory]::CreateDirectory($modelsItem) | Out-Null }
Set-Content -Path "$modelsItem/warp_scroll.json" -Value '{"parent":"minecraft:item/generated","textures":{"layer0":"minecraft:item/warp_scroll"}}'
Set-Content -Path "$modelsItem/warp_stone.json" -Value '{"parent":"minecraft:item/generated","textures":{"layer0":"minecraft:item/warp_stone"}}'
Set-Content -Path "$modelsItem/waystone.json" -Value '{"parent":"minecraft:item/generated","textures":{"layer0":"minecraft:item/waystone"}}'

$itemsDir = "$base/items"
if (-not (Test-Path $itemsDir)) { [System.IO.Directory]::CreateDirectory($itemsDir) | Out-Null }
Set-Content -Path "$itemsDir/warp_scroll.json" -Value '{"model":{"type":"minecraft:model","model":"minecraft:item/warp_scroll"}}'
Set-Content -Path "$itemsDir/warp_stone.json" -Value '{"model":{"type":"minecraft:model","model":"minecraft:item/warp_stone"}}'
Set-Content -Path "$itemsDir/waystone.json" -Value '{"model":{"type":"minecraft:model","model":"minecraft:item/waystone"}}'

$modelsBlock = "$base/models/block"
if (-not (Test-Path $modelsBlock)) { [System.IO.Directory]::CreateDirectory($modelsBlock) | Out-Null }
Set-Content -Path "$modelsBlock/waystone.json" -Value '{"parent":"minecraft:block/cube_column","textures":{"end":"minecraft:block/waystone_top","side":"minecraft:block/waystone"}}'

$blockstates = "$base/blockstates"
if (-not (Test-Path $blockstates)) { [System.IO.Directory]::CreateDirectory($blockstates) | Out-Null }
Set-Content -Path "$blockstates/waystone.json" -Value '{"variants":{"":{"model":"minecraft:block/waystone"}}}'

Write-Host "All textures, CIT configurations, and models generated successfully!"
