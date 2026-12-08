#!/usr/bin/env python3
"""Regenerate the terminal font subsets from FiraCode Nerd Font and Unifont."""

from argparse import ArgumentParser
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont


FONT_DIR = Path(__file__).resolve().parents[1] / "i-cast-fireball/src/terminal/fonts"
PRIMARY = set(range(0x20, 0x7F)) | set(map(ord, "←→∎─│╭╮╯╰╱╲█░▒▓"))
FALLBACK = set(map(ord, "‾⅃"))


def write_subset(source, output, family, codepoints):
    options = subset.Options()
    options.ignore_missing_unicodes = False
    options.notdef_outline = True
    # The terminal rasterizer maps each cell directly to a glyph.
    options.layout_features = []
    subsetter = subset.Subsetter(options=options)
    subsetter.populate(unicodes=codepoints)

    with TTFont(source, recalcTimestamp=False) as font:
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
        if "CFF " in font:
            # Keep the CFF name consistent with the OpenType name table.
            cff = font["CFF "].cff
            cff.fontNames[0] = postscript_name
        font.save(FONT_DIR / output)


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("fira_code", type=Path, help="FiraCodeNerdFont-Regular.ttf")
    parser.add_argument("unifont", type=Path, help="unifont-18.0.02.otf")
    args = parser.parse_args()

    FONT_DIR.mkdir(parents=True, exist_ok=True)
    write_subset(args.fira_code, "FireballMono-Regular.ttf", "Fireball Mono", PRIMARY)
    write_subset(args.unifont, "FireballSymbols-Regular.otf", "Fireball Symbols", FALLBACK)


if __name__ == "__main__":
    main()
