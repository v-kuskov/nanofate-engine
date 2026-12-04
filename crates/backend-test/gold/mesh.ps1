$root = Join-Path $PSScriptRoot "../../.."
$gold = Join-Path $root "data/gold"

magick -size 64x64 xc:black `
    -fill "#ff0000" -draw "rectangle 0,0 31,31" `
    -fill "#00ff00" -draw "rectangle 32,0 63,31" `
    -fill "#0000ff" -draw "rectangle 0,32 31,63" `
    -fill "#ffffff" -draw "rectangle 32,32 63,63" `
    -alpha set -channel A -evaluate set 100% +channel -depth 8 -type TrueColorAlpha -define png:color-type=6 "PNG32:$(Join-Path $gold 'mesh_draw_tasks.png')"

magick -size 64x64 xc:black `
    -fill "#ff0000" -draw "rectangle 0,0 31,31" `
    -fill "#00ff00" -draw "rectangle 32,0 63,31" `
    -alpha set -channel A -evaluate set 100% +channel -depth 8 -type TrueColorAlpha -define png:color-type=6 "PNG32:$(Join-Path $gold 'mesh_draw_tasks_indirect.png')"

magick -size 64x64 xc:black `
    -fill "#ff0000" -draw "rectangle 0,0 31,31" `
    -alpha set -channel A -evaluate set 100% +channel -depth 8 -type TrueColorAlpha -define png:color-type=6 "PNG32:$(Join-Path $gold 'mesh_task_shader_culls.png')"
