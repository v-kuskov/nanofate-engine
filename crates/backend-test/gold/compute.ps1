$root = Join-Path $PSScriptRoot "../../.."
$gold = Join-Path $root "data/gold"

magick -size 4x4 xc:black -alpha set `
    -channel R -fx "(i*50+40)/255" `
    -channel G -fx "(200-j*40)/255" `
    -channel B -fx "(j*30+60)/255" `
    -channel A -fx "(255-j*40)/255" `
    +channel -depth 8 -type TrueColorAlpha -define png:color-type=6 "PNG32:$(Join-Path $gold 'compute_storage_image_write.png')"
