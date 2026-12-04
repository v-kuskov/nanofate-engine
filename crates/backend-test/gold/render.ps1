$root = Join-Path $PSScriptRoot "../../.."
$gold = Join-Path $root "data/gold"

magick -size 64x64 "xc:#336699" -alpha set -channel A -evaluate set 100% +channel -depth 8 -type TrueColorAlpha -define png:color-type=6 "PNG32:$(Join-Path $gold 'render_clear_color.png')"

function New-Gold {
    param([string]$Name, [string]$Background, [string[]]$Shapes)
    $arguments = @('-size', '64x64', "xc:$Background")
    foreach ($shape in $Shapes) {
        $fill, $geometry = $shape -split '\|', 2
        $arguments += @('-fill', $fill, '-draw', $geometry)
    }
    $arguments += @('-alpha', 'set', '-channel', 'A', '-evaluate', 'set', '100%', '+channel', '-depth', '8', '-type', 'TrueColorAlpha', '-define', 'png:color-type=6', "PNG32:$(Join-Path $gold "$Name.png")")
    & magick @arguments
}

New-Gold -Name 'render_fullscreen_triangle' -Background '#336699' -Shapes @(
    '#cc6633|rectangle 32,0 63,31',
    '#33cc99|rectangle 0,32 31,63',
    '#cccc33|rectangle 32,32 63,63'
)

New-Gold -Name 'render_viewport_and_scissor' -Background '#000000' -Shapes @(
    '#ff0000|rectangle 0,0 31,31',
    '#00ff00|rectangle 40,40 55,55'
)

New-Gold -Name 'render_load_keeps_previous_contents' -Background '#336699' -Shapes @(
    '#ff0000|rectangle 0,0 31,31',
    '#00ff00|rectangle 32,0 63,31'
)

New-Gold -Name 'render_depth_test_keeps_nearer' -Background '#33cc33' -Shapes @(
    '#cc3333|rectangle 32,0 63,63'
)

New-Gold -Name 'render_blend_additive' -Background '#6699cc' -Shapes @(
    '#336699|rectangle 32,0 63,63'
)

New-Gold -Name 'render_draw_indirect' -Background '#000000' -Shapes @(
    '#cc0000|rectangle 0,0 31,63',
    '#0000cc|rectangle 32,0 63,63'
)

New-Gold -Name 'render_draw_indirect_count' -Background '#ff0000' -Shapes @(
    '#00ff00|rectangle 0,16 63,31',
    '#0000ff|rectangle 0,32 63,47',
    '#ffff00|rectangle 0,48 63,63'
)

New-Gold -Name 'render_vertex_fetch_by_index' -Background '#336699' -Shapes @(
    '#cc6633|rectangle 16,16 47,47'
)
