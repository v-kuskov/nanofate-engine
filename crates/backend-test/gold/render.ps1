$root = Join-Path $PSScriptRoot "../../.."
$gold = Join-Path $root "data/gold"

magick -size 64x64 "xc:#336699" -alpha set -channel A -evaluate set 100% +channel -depth 8 -type TrueColorAlpha -define png:color-type=6 "PNG32:$(Join-Path $gold 'render_clear_color.png')"
