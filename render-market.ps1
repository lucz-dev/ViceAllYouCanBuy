param([switch]$UseExisting)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
Add-Type -AssemblyName System.Drawing
if(!$UseExisting){
    cargo run --locked --example render_icons
    if($LASTEXITCODE){throw "Icon rendering failed"}
    cargo test --offline --locked --lib phone::tests::preview -- --ignored
    if($LASTEXITCODE){throw 'Preview failed'}
    Copy-Item scripts/vice_market_assets/tile-*.png previews/ -Force
}
function Write-PhonePair([string]$a,[string]$b,[string]$out,[int]$width,[int]$height) {
    $bmp=[Drawing.Bitmap]::new((2*$width+72),($height+48))
    $g=[Drawing.Graphics]::FromImage($bmp)
    $g.Clear([Drawing.Color]::FromArgb(28,38,43))
    $g.InterpolationMode='HighQualityBicubic'
    $x=24
    foreach($name in @($a,$b)){
        $im=[Drawing.Image]::FromFile((Resolve-Path "previews/$name.png").Path)
        $g.DrawImage($im,[Drawing.Rectangle]::new($x,24,$width,$height))
        $im.Dispose()
        $x+=$width+24
    }
    $g.Dispose()
    $bmp.Save((Join-Path (Resolve-Path previews).Path "$out.png"),[Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}
Write-PhonePair 'wake' 'keys' 'wake-keys' 384 768
Write-PhonePair 'exterior' 'interior' 'gallery' 384 768
Write-PhonePair 'hangar' 'pickup' 'collection' 384 768
Write-PhonePair 'tile-wake' 'tile-keys' 'icons' 144 144
