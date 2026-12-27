"""Makes src/ui/icons.rs from Lucide's drawings (npm: lucide-static). Usage: icons.py <folder with the .svg files>"""
import sys, re, xml.etree.ElementTree as ET
from fontTools.svgLib.path import parse_path
from fontTools.svgLib.path.shapes import PathBuilder
from fontTools.pens.recordingPen import RecordingPen
from fontTools.pens.basePen import BasePen
import os
here = os.path.dirname(os.path.abspath(__file__))
src = sys.argv[1]
f = lambda v: re.sub(r'\.?0+$', '', f'{v:.2f}') if '.' in f'{v:.2f}' else f'{v:.2f}'
def one(e):
    tag = e.tag.split('}')[1]
    if tag == 'path': d = e.get('d')
    else:
        b = PathBuilder(); b.add_path_from_element(e); d = b.paths[0]
    p = RecordingPen(); parse_path(d, p)
    o = []; now = (0, 0)
    for op, a in p.value:
        if op == 'moveTo': o.append('M' + ' '.join(f(v) for v in a[0])); now = a[0]
        elif op == 'lineTo': o.append('L' + ' '.join(f(v) for v in a[0])); now = a[0]
        elif op == 'curveTo': o.append('C' + ' '.join(f(v) for q in a for v in q)); now = a[-1]
        elif op == 'qCurveTo':
            c, e2 = a; c1 = tuple(now[i] + (c[i] - now[i]) * 2 / 3 for i in (0, 1)); c2 = tuple(e2[i] + (c[i] - e2[i]) * 2 / 3 for i in (0, 1))
            o.append('C' + ' '.join(f(v) for q in (c1, c2, e2) for v in q)); now = e2
        elif op == 'closePath': o.append('Z')
    return ''.join(o)
out = ['//! Made by tools/icons.py from tools/icons.txt. Drawings: Lucide, ISC licence.', 'use super::motion::Icon;', '']
consts, table = [], []
for line in open(os.path.join(here, 'icons.txt')):
    w = line.split()
    if not w: continue
    name = (w[1] if len(w) > 1 else w[0]).upper().replace('-', '_')
    parts = [one(e) for e in ET.parse(f'{src}/{w[0]}.svg').getroot() if e.tag.split('}')[1] in ('path', 'rect', 'circle', 'line', 'polyline', 'polygon', 'ellipse')]
    consts.append(f'pub const {name}: Icon = Icon({len(table)});'); table.append('    &[' + ', '.join(f'"{p}"' for p in parts) + '],')
    if '-v' in sys.argv: print(name, *[f'\n   {i}: {p}' for i, p in enumerate(parts)])
open(os.path.join(here, '../src/ui/icons.rs'), 'w').write('\n'.join(out + consts + ['', '/// The lines of every icon, part by part, on a board of 24 by 24.', 'pub static LINES: &[&[&str]] = &['] + table + ['];']) + '\n')
