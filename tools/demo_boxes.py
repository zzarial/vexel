"""Build the demo pack against JetBrains Mono's 600-unit advance and baseline."""

import xml.etree.ElementTree as ET

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import parse_path


def box_path(name):
    _, side = name.split("_")
    thickness = 125
    if side in ("top", "bottom"):
        return f"M0 0 H625 V{thickness} H0 Z"
    if side in ("left", "right"):
        return f"M0 0 V1375 H{thickness} V0 Z"
    return f"M0 0 H625 V{thickness} H{thickness} V1375 H0 Z"


def build_demo_font(family, icons, directory, output):
    font = FontBuilder(1000, isTTF=True)
    glyphs = {".notdef": TTGlyphPen(None).glyph()}
    metrics = {".notdef": (600, 0)}
    for name, icon in icons.items():
        pen = TTGlyphPen(None)
        if name.startswith("box_"):
            side = name.split("_")[-1]
            left = side in ("left", "tl", "bl")
            top = side in ("top", "tl", "tr")
            transform = (1 if left else -1, 0, 0, -1 if top else 1,
                         0 if left else 625, 1062 if top else -313)
            if side in ("top", "bottom"):
                transform = (1, 0, 0, transform[3], 0, transform[5])
            elif side in ("left", "right"):
                transform = (transform[0], 0, 0, 1, transform[4], -313)
            path = box_path(name)
        else:
            svg = ET.parse(directory / icon["svg"]).getroot()
            path = svg.find("{http://www.w3.org/2000/svg}path").attrib["d"]
            transform = (26, 0, 0, -26, -12, 685)
        parse_path(path, TransformPen(Cu2QuPen(pen, 1.0, False), transform))
        glyph = pen.glyph()
        glyph.recalcBounds(None)
        glyphs[name] = glyph
        metrics[name] = (600, glyph.xMin)

    font.setupGlyphOrder(list(glyphs))
    font.setupCharacterMap({int(icon["codepoint"][2:], 16): name for name, icon in icons.items()})
    font.setupGlyf(glyphs)
    font.setupHorizontalMetrics(metrics)
    font.setupHorizontalHeader(ascent=1020, descent=-300)
    font.setupNameTable({"familyName": family, "styleName": "Regular", "fullName": family,
                         "psName": "VexelIcon-vexel-demo"})
    font.setupOS2(sTypoAscender=1020, sTypoDescender=-300, usWinAscent=1075, usWinDescent=325)
    font.setupPost(isFixedPitch=1)
    font.save(output)
