"""
Generates the font fixtures kern.ttf, gpos.ttf and mapped.ttf from
OpenSans-Regular.ttf. Run from the repository root:
python crates/assets-pipeline/fonts/make.py
"""
import os
from fontTools.ttLib import TTFont, newTable
from fontTools import subset
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.ttLib.tables._c_m_a_p import CmapSubtable
from fontTools.ttLib.tables._g_l_y_f import Glyph
from fontTools.ttLib.tables._k_e_r_n import KernTable_format_0

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
SRC = os.path.join(ROOT, 'data', 'fonts', 'OpenSans-Regular.ttf')
OUT = os.path.join(ROOT, 'data', 'fonts')
os.makedirs(OUT, exist_ok=True)

def subset_font(unicodes):
    font = TTFont(SRC)
    options = subset.Options()
    options.layout_features = ['*']
    options.notdef_outline = True
    options.recalc_bounds = False
    options.drop_tables += ['DSIG', 'GPOS', 'GSUB', 'GDEF']
    subsetter = subset.Subsetter(options=options)
    subsetter.populate(unicodes=unicodes)
    subsetter.subset(font)
    return font

def add_kern(font, pairs):
    table = newTable('kern')
    table.version = 0
    st = KernTable_format_0()
    st.version = 0
    st.coverage = 1
    st.kernTable = pairs
    table.kernTables = [st]
    font['kern'] = table

unicodes = [0x20, 0x41, 0x54, 0x56, 0x57]
pairs = {
    ('space', 'A'): -113,
    ('A', 'T'): -40,
    ('A', 'V'): -80,
    ('A', 'W'): -50,
    ('V', 'A'): -80,
}

kern_font = subset_font(unicodes)
add_kern(kern_font, pairs)
kern_font.save(os.path.join(OUT, 'kern.ttf'))

gpos_font = subset_font(unicodes)
addOpenTypeFeaturesFromString(gpos_font, "feature kern { pos A V -120; pos V A -120; } kern;")
add_kern(gpos_font, pairs)
gpos_font.save(os.path.join(OUT, 'gpos.ttf'))

# mapped.ttf keeps the five Latin outlined glyphs and adds one empty glyph for
# every codepoint of the private use range U+E000..U+F76F. The range is mapped
# through a format 13 subtable, so the cmap holds 6005 codepoints that resolve
# to 6005 distinct glyph ids: a font that maps more than 5000 glyphs.
mapped_font = subset_font(unicodes)
add_kern(mapped_font, pairs)

glyph_order = list(mapped_font.getGlyphOrder())
glyf = mapped_font['glyf']
hmtx = mapped_font['hmtx'].metrics
private_glyphs = {}
for codepoint in range(0xE000, 0xF770):
    name = 'pua%04X' % codepoint
    glyph_order.append(name)
    glyf.glyphs[name] = Glyph()
    hmtx[name] = (0, 0)
    private_glyphs[codepoint] = name
mapped_font.setGlyphOrder(glyph_order)
mapped_font['maxp'].numGlyphs = len(glyph_order)

latin = dict(mapped_font.getBestCmap())
latin_subtable = CmapSubtable.newSubtable(4)
latin_subtable.platformID = 3
latin_subtable.platEncID = 1
latin_subtable.language = 0
latin_subtable.cmap = latin

private_subtable = CmapSubtable.newSubtable(13)
private_subtable.platformID = 3
private_subtable.platEncID = 10
private_subtable.language = 0
private_subtable.cmap = private_glyphs

mapped_font['cmap'].tables = [latin_subtable, private_subtable]
mapped_font.save(os.path.join(OUT, 'mapped.ttf'))
