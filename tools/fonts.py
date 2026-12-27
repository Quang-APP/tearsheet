"""Makes the app's two small font files from the npm package @fontsource/bricolage-grotesque.
  python3 tools/fonts.py <unpacked package>"""
import sys, re, os
from fontTools.merge import Merger
from fontTools.ttLib import TTFont
from fontTools import subset
bric = sys.argv[1]
out = os.path.join(os.path.dirname(__file__), "..", "assets", "fonts")
tmp = "/tmp/smock-fonts"; os.makedirs(tmp, exist_ok=True)
for w in ("400", "600"):
    parts = []
    for s in ("latin", "latin-ext", "vietnamese"):
        f = TTFont(f"{bric}/files/bricolage-grotesque-{s}-{w}-normal.woff2"); f.flavor = None
        p = f"{tmp}/{s}{w}.ttf"; f.save(p); parts.append(p)
    m = Merger().merge(parts); m.save(f"{tmp}/m{w}.ttf")
    o = subset.Options(); o.layout_features = ["kern", "liga", "calt", "ccmp", "mark", "mkmk", "tnum", "locl"]; o.hinting = False; o.name_IDs = [0, 1, 2, 13, 14]
    f = subset.load_font(f"{tmp}/m{w}.ttf", o); s = subset.Subsetter(o)
    s.populate(unicodes=list(range(0x20, 0x250)) + list(range(0x300, 0x330)) + list(range(0x1ea0, 0x1efa)) + [0x2013, 0x2014, 0x2018, 0x2019, 0x201c, 0x201d, 0x2026, 0x20ab, 0x2022, 0x00d7, 0x00b0, 0x2192, 0x2212])
    s.subset(f); f.save(f"{out}/Bricolage-{w}.ttf")
