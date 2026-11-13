"""Static Inter instances for Slint, cut from ui/fonts/InterVariable.ttf.

Slint (jethac/slint 56ba0eb, Skia renderer) neither applies the `wght` axis of
an embedded variable font nor resolves every weight of it, so the shell ships
static instances at the weights packages/ui uses. Each is the variable font
pinned at opsz=14 (Chromium's optical size for <=14px text) and one wght, named
family "Inter" with a matching usWeightClass.

    uv run --with fonttools==4.60.1 python tools/gen-inter-instances.py
"""
from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

FONTS = Path(__file__).resolve().parent.parent / "ui" / "fonts"
WEIGHTS = {400: "Regular", 500: "Medium", 600: "SemiBold", 650: "SemiBold650", 700: "Bold"}

for weight, style in WEIGHTS.items():
    font = TTFont(FONTS / "InterVariable.ttf")
    static = instancer.instantiateVariableFont(font, {"wght": weight, "opsz": 14})
    static["OS/2"].usWeightClass = weight
    static["OS/2"].fsSelection = (static["OS/2"].fsSelection & ~0b1100001) | (0b1000000 if weight == 400 else 0)
    static["head"].macStyle = 0
    names = static["name"]
    for record in list(names.names):
        if record.nameID in (16, 17, 21, 22, 25):
            names.removeNames(nameID=record.nameID)
    for platform in ((3, 1, 0x409), (1, 0, 0)):
        names.setName("Inter", 1, *platform)
        names.setName(style if weight != 400 else "Regular", 2, *platform)
        names.setName(f"Inter {style}", 4, *platform)
        names.setName(f"Inter-{style}", 6, *platform)
    static.save(FONTS / f"Inter-{weight}.ttf")
    print(f"Inter-{weight}.ttf")
