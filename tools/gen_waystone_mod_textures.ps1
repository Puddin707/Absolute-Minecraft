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
            $ch = $row[$x].ToString()
            $color = $palette[$ch]
            if ($null -eq $color) {
                Write-Host "Warning: unmapped character '$ch' at ($x, $y) in $filePath"
                $color = [System.Drawing.Color]::FromArgb(255, 255, 0, 255)
            }
            $bmp.SetPixel($x, $y, $color)
        }
    }
    $bmp.Save($filePath, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    $len = (Get-Item $filePath).Length
    Write-Host "Generated ($len bytes): $filePath"
}

# Palettes with 100% solid, non-transparent colors
# 1. Base palette: deep dark stone bricks with subtle moss & bevels
$basePal = @{
    '.' = [System.Drawing.Color]::FromArgb(255, 24, 25, 30)
    'B' = [System.Drawing.Color]::FromArgb(255, 24, 25, 30)
    'D' = [System.Drawing.Color]::FromArgb(255, 38, 40, 48)
    'M' = [System.Drawing.Color]::FromArgb(255, 54, 57, 68)
    'L' = [System.Drawing.Color]::FromArgb(255, 76, 80, 94)
    'H' = [System.Drawing.Color]::FromArgb(255, 105, 110, 126)
    'G' = [System.Drawing.Color]::FromArgb(255, 42, 68, 52)  # moss dark
    'S' = [System.Drawing.Color]::FromArgb(255, 62, 98, 70)  # moss light
}

# 2. Pillar palette: stone with engraved vertical channels & glowing cyan/purple runes
$pillarPal = @{
    '.' = [System.Drawing.Color]::FromArgb(255, 30, 32, 40)
    'B' = [System.Drawing.Color]::FromArgb(255, 20, 22, 28)
    'D' = [System.Drawing.Color]::FromArgb(255, 36, 38, 46)
    'M' = [System.Drawing.Color]::FromArgb(255, 52, 56, 66)
    'L' = [System.Drawing.Color]::FromArgb(255, 74, 78, 92)
    'H' = [System.Drawing.Color]::FromArgb(255, 100, 106, 122)
    'C' = [System.Drawing.Color]::FromArgb(255, 0, 210, 220)   # glowing cyan
    'W' = [System.Drawing.Color]::FromArgb(255, 180, 255, 255) # bright core
    'P' = [System.Drawing.Color]::FromArgb(255, 150, 45, 210)  # purple rune border
    'G' = [System.Drawing.Color]::FromArgb(255, 45, 72, 56)   # moss
}

# 3. Top palette: carved capstone with magical inlaid emblem
$topPal = @{
    '.' = [System.Drawing.Color]::FromArgb(255, 28, 30, 38)
    'B' = [System.Drawing.Color]::FromArgb(255, 20, 22, 28)
    'D' = [System.Drawing.Color]::FromArgb(255, 36, 38, 46)
    'M' = [System.Drawing.Color]::FromArgb(255, 52, 56, 66)
    'L' = [System.Drawing.Color]::FromArgb(255, 74, 78, 92)
    'H' = [System.Drawing.Color]::FromArgb(255, 100, 106, 122)
    'P' = [System.Drawing.Color]::FromArgb(255, 130, 35, 190)
    'C' = [System.Drawing.Color]::FromArgb(255, 0, 225, 230)
    'W' = [System.Drawing.Color]::FromArgb(255, 200, 255, 255)
}

# 4. Item palettes
$scrollPal = @{
    '.' = [System.Drawing.Color]::FromArgb(0, 0, 0, 0)
    'D' = [System.Drawing.Color]::FromArgb(255, 112, 92, 60)
    'L' = [System.Drawing.Color]::FromArgb(255, 226, 214, 178)
    'H' = [System.Drawing.Color]::FromArgb(255, 245, 238, 215)
    'M' = [System.Drawing.Color]::FromArgb(255, 180, 160, 120)
    'R' = [System.Drawing.Color]::FromArgb(255, 150, 40, 210)
    'B' = [System.Drawing.Color]::FromArgb(255, 85, 20, 130)
    'G' = [System.Drawing.Color]::FromArgb(255, 0, 240, 220)
    'W' = [System.Drawing.Color]::FromArgb(255, 210, 255, 255)
}

$stonePal = @{
    '.' = [System.Drawing.Color]::FromArgb(0, 0, 0, 0)
    'D' = [System.Drawing.Color]::FromArgb(255, 24, 18, 36)
    'M' = [System.Drawing.Color]::FromArgb(255, 45, 34, 66)
    'H' = [System.Drawing.Color]::FromArgb(255, 75, 60, 105)
    'P' = [System.Drawing.Color]::FromArgb(255, 110, 20, 150)
    'V' = [System.Drawing.Color]::FromArgb(255, 175, 45, 215)
    'C' = [System.Drawing.Color]::FromArgb(255, 0, 215, 215)
    'W' = [System.Drawing.Color]::FromArgb(255, 180, 255, 255)
}

# Pixel Arts (16x16)
$baseArt = @(
    "HHHHHHHHHHHHHHHH",
    "HLLLLLLLLLLLLLLD",
    "HLMMMMMMMMMMMMMD",
    "HLMDDDDDDDDDDDMD",
    "HLMDMGGSMMSMDDMD",
    "HLMDMGGSMMSMDDMD",
    "HLMDMMMMMMMMDDMD",
    "HLMDDDDDDDDDDDMD",
    "HLMDDDDDDDDDDDMD",
    "HLMDMMMMMMMMDDMD",
    "HLMDMMSMMGGMDDMD",
    "HLMDMMSMMGGMDDMD",
    "HLMDDDDDDDDDDDMD",
    "HLMMMMMMMMMMMMMD",
    "HDDDDDDDDDDDDDDD",
    "BBBBBBBBBBBBBBBB"
)

$pillarArt = @(
    "HHHHHHHHHHHHHHHH",
    "HLLLLLLLLLLLLLLD",
    "HLMMMDDDDDDMMMMD",
    "HLMMDBBPPBBDMMMD",
    "HLMDDBPCCPBBDMMD",
    "HLMDDBPCWCPBDMMD",
    "HLMMDBBPPBBDMMMD",
    "HLMMMDDBBDDMMMMD",
    "HLMMMDDBBDDMMMMD",
    "HLMMDBBPPBBDMMMD",
    "HLMDDBPCWCPBDMMD",
    "HLMDDBPCCPBBDMMD",
    "HLMMDBBPPBBDMMMD",
    "HLMMMDDDDDDMMMMD",
    "HDDDDDDDDDDDDDDD",
    "BBBBBBBBBBBBBBBB"
)

$topArt = @(
    "BBBBBBBBBBBBBBBB",
    "BHHHHHHHHHHHHHHB",
    "BHLLLLLLLLLLLLHB",
    "BHLMMMDDDMMMMLHB",
    "BHLMDBPCCPBMLMHB",
    "BHLMDBPCWCPMLMHB",
    "BHLMDBPCWCPMLMHB",
    "BHLMDBPCCPBMLMHB",
    "BHLMDBPCCPBMLMHB",
    "BHLMDBPCWCPMLMHB",
    "BHLMDBPCWCPMLMHB",
    "BHLMDBPCCPBMLMHB",
    "BHLMMMDDDMMMMLHB",
    "BHDDDDDDDDDDDDDB",
    "BBBBBBBBBBBBBBBB",
    "BBBBBBBBBBBBBBBB"
)

$runesArt = @(
    "MMMMMMMMMMMMMMMM",
    "MMMMMMMMMMMMMMMM",
    "....PPCCCCPP....",
    "...PCCWWWWCCP...",
    "..PCWWCCCCWWCP..",
    "..PCWCP..PCWCP..",
    ".PCWCP....PCWCP.",
    ".PCWCP....PCWCP.",
    ".PCWCP....PCWCP.",
    ".PCWCP....PCWCP.",
    ".PCWCP....PCWCP.",
    "..PCWCP..PCWCP..",
    "..PCWWCCCCWWCP..",
    "...PCCWWWWCCP...",
    "....PPCCCCPP....",
    "MMMMMMMMMMMMMMMM"
)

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

# Output destinations:
# 1. Inside the mod folder
$modTexBlock = "horizon-mods/waystones/assets/waystones/textures/block"
$modTexItem = "horizon-mods/waystones/assets/waystones/textures/item"

Generate-Texture "$modTexBlock/waystone_base.png" $baseArt $basePal
Generate-Texture "$modTexBlock/waystone_pillar.png" $pillarArt $pillarPal
Generate-Texture "$modTexBlock/waystone_runes.png" $runesArt $pillarPal
Generate-Texture "$modTexBlock/waystone_top.png" $topArt $topPal
Generate-Texture "$modTexItem/waystone.png" $stoneArt $stonePal
Generate-Texture "$modTexItem/warp_scroll.png" $scrollArt $scrollPal
Generate-Texture "$modTexItem/warp_stone.png" $stoneArt $stonePal

# 2. Also inside prepared assets folder (waystones namespace)
$prepTexBlock = ".local/horizon-client/26.3/assets/waystones/textures/block"
$prepTexItem = ".local/horizon-client/26.3/assets/waystones/textures/item"

Generate-Texture "$prepTexBlock/waystone_base.png" $baseArt $basePal
Generate-Texture "$prepTexBlock/waystone_pillar.png" $pillarArt $pillarPal
Generate-Texture "$prepTexBlock/waystone_runes.png" $runesArt $pillarPal
Generate-Texture "$prepTexBlock/waystone_top.png" $topArt $topPal
Generate-Texture "$prepTexItem/waystone.png" $stoneArt $stonePal
Generate-Texture "$prepTexItem/warp_scroll.png" $scrollArt $scrollPal
Generate-Texture "$prepTexItem/warp_stone.png" $stoneArt $stonePal

# 3. Also inside prepared assets folder (minecraft namespace) as seamless fallback
$mcTexBlock = ".local/horizon-client/26.3/assets/minecraft/textures/block"
$mcTexItem = ".local/horizon-client/26.3/assets/minecraft/textures/item"

Generate-Texture "$mcTexBlock/waystone_base.png" $baseArt $basePal
Generate-Texture "$mcTexBlock/waystone_pillar.png" $pillarArt $pillarPal
Generate-Texture "$mcTexBlock/waystone_runes.png" $runesArt $pillarPal
Generate-Texture "$mcTexBlock/waystone_top.png" $topArt $topPal
Generate-Texture "$mcTexBlock/waystone.png" $pillarArt $pillarPal
Generate-Texture "$mcTexItem/waystone.png" $stoneArt $stonePal
Generate-Texture "$mcTexItem/warp_scroll.png" $scrollArt $scrollPal
Generate-Texture "$mcTexItem/warp_stone.png" $stoneArt $stonePal

Write-Host "All authentic Waystone textures generated successfully!"
