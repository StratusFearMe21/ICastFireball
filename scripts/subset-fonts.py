#!/usr/bin/env python3
"""Regenerate the terminal font subsets from FiraCode Nerd Font and Unifont."""

from argparse import ArgumentParser
from pathlib import Path

from fontTools import subset
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.ttLib.scaleUpem import scale_upem

FONT_DIR = Path(__file__).resolve().parents[1] / "assets/fonts"
PRIMARY = set(range(0x20, 0x7F)) | set(map(ord, "×…←→∎─│╭╮╯╰╱╲█░▒▓"))
FALLBACK = set(map(ord, "‾⅃"))


def subset_font(font, family, codepoints):
    options = subset.Options()
    options.ignore_missing_unicodes = False
    options.notdef_outline = True
    # The terminal rasterizer maps each cell directly to a glyph.
    options.layout_features = []
    subsetter = subset.Subsetter(options=options)
    subsetter.populate(unicodes=codepoints)
    subsetter.subset(font)

    postscript_name = family.replace(" ", "") + "-Regular"
    names = font["name"]
    for name_id, value in {
        1: family,
        3: postscript_name,
        4: family + " Regular",
        6: postscript_name,
    }.items():
        names.removeNames(nameID=name_id)
        names.setName(value, name_id, 3, 1, 0x0409)
    for name_id in (16, 17, 18, 21, 22):
        names.removeNames(nameID=name_id)


def fit_symbol_cells(symbols, primary, width):
    source = symbols["hhea"]
    target = primary["hhea"]
    scale = (target.ascent - target.descent) / (source.ascent - source.descent)
    baseline_shift = target.ascent - scale * source.ascent

    # Map each Unifont cell onto the primary cell, including the space around the ink.
    glyphs = symbols.getGlyphSet()
    outlines = {}
    for name in symbols.getGlyphOrder():
        glyph = glyphs[name]
        transform = (width / glyph.width, 0, 0, scale, 0, baseline_shift)
        pen = T2CharStringPen(None, glyphs)
        glyph.draw(TransformPen(pen, transform))
        outlines[name] = pen.getCharString()

    # Scale the remaining OpenType metrics and give the CFF outlines the same advance as hmtx.
    scale_upem(symbols, primary["head"].unitsPerEm)
    FontBuilder(font=symbols).setupCFF(
        symbols["name"].getDebugName(6),
        {"isFixedPitch": True},
        outlines,
        {"defaultWidthX": width},
    )
    for name, outline in outlines.items():
        bounds = outline.calcBounds(None)
        symbols["hmtx"][name] = (width, round(bounds[0]) if bounds else 0)

    source.ascent, source.descent, source.lineGap = (
        target.ascent,
        target.descent,
        target.lineGap,
    )
    for field in (
        "sTypoAscender",
        "sTypoDescender",
        "sTypoLineGap",
        "usWinAscent",
        "usWinDescent",
    ):
        setattr(symbols["OS/2"], field, getattr(primary["OS/2"], field))


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("fira_code", type=Path, help="FiraCodeNerdFont-Regular.ttf")
    parser.add_argument("unifont", type=Path, help="unifont-18.0.02.otf")
    args = parser.parse_args()

    FONT_DIR.mkdir(parents=True, exist_ok=True)
    with (
        TTFont(args.fira_code, recalcTimestamp=False) as primary,
        TTFont(args.unifont, recalcTimestamp=False) as symbols,
    ):
        subset_font(primary, "Fireball Mono", PRIMARY)
        subset_font(symbols, "Fireball Symbols", FALLBACK)
        # The terminal renderer measures its cell using '0' from the primary font.
        metrics = primary["hmtx"].metrics
        width = metrics[primary.getBestCmap()[ord("0")]][0]
        for name, (_, bearing) in metrics.items():
            metrics[name] = (width, bearing)
        fit_symbol_cells(symbols, primary, width)
        for font in (primary, symbols):
            font["OS/2"].xAvgCharWidth = width
            font["OS/2"].panose.bProportion = 9  # Monospaced
            font["post"].isFixedPitch = 1
        primary.save(FONT_DIR / "FireballMono-Regular.ttf")
        symbols.save(FONT_DIR / "FireballSymbols-Regular.otf")


if __name__ == "__main__":
    main()
