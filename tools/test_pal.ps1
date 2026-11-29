Add-Type -AssemblyName System.Drawing

$pal = @{
    'H' = [System.Drawing.Color]::FromArgb(255, 105, 110, 126)
    'L' = [System.Drawing.Color]::FromArgb(255, 76, 80, 94)
}
$str = "HL"
$ch0 = $str[0]
$col1 = $pal[$ch0]
$col2 = $pal[[string]$ch0]
$col3 = $pal[$ch0.ToString()]

Write-Host "Direct char lookup: $col1"
Write-Host "String cast lookup: $col2"
Write-Host "ToString lookup: $col3"
