$root = Join-Path $PSScriptRoot "../../.."
$gold = Join-Path $root "data/gold"

magick -size 32x32 xc:black `
    -fill "#ffff00" -draw "rectangle 0,0 15,31" `
    -fill "#0000ff" -draw "rectangle 16,0 31,31" `
    -alpha set -channel A -evaluate set 100% +channel -depth 8 -type TrueColorAlpha -define png:color-type=6 "PNG32:$(Join-Path $gold 'ray_tracing_trace_hit_and_miss.png')"
