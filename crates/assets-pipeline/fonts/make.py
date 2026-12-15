"""
Generates the pair kerning fixtures for ticket 69 from OpenSans-Regular.ttf.
Run from the repository root: python crates/assets-pipeline/fonts/make.py
"""
import os
from fontTools.ttLib import TTFont, newTable
from fontTools import subset
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.ttLib.tables._c_m_a_p import CmapSubtable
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

# wide.ttf maps the private use range U+E000..U+F388 to the glyph T, so one zone
# holds 5001 Glyphs of a font whose cmap is above 5000 codepoints.
wide_font = subset_font(unicodes)
add_kern(wide_font, pairs)
cmap = dict(wide_font.getBestCmap())
for codepoint in range(0xE000, 0xF389):
    cmap[codepoint] = 'T'
subtable = CmapSubtable.newSubtable(4)
subtable.platformID = 3
subtable.platEncID = 1
subtable.language = 0
subtable.cmap = cmap
wide_font['cmap'].tables = [subtable]
wide_font.save(os.path.join(OUT, 'wide.ttf'))
