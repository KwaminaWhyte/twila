#!/usr/bin/env python3
"""Generate the icon table that Android and the web preview draw `Icon` with.

Twila names icons with SF Symbol names (docs/03: iOS draws SF Symbols). Other
platforms draw the closest Material Icons glyph (Apache License 2.0, see
hosts/android/twila/NOTICE), as a 24x24 SVG path. This script reads the
Material Icons font and its glyph map, and rewrites:

  hosts/android/twila/src/main/java/dev/twila/Icons.kt
  the block between `icons:begin` and `icons:end` in crates/twila-cli/src/web.html

Usage (fontTools is a dev-time tool, not a project dependency):

  python3 -m venv /tmp/icons && /tmp/icons/bin/pip install fonttools
  /tmp/icons/bin/python tools/icons/gen.py MaterialIcons.ttf MaterialIcons.json

To add an icon, add its SF Symbol name and Material name to MAP and rerun.
"""

import json
import pathlib
import sys

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

# SF Symbol name -> Material Icons name. Outline SF names map to the filled
# Material glyph where the font has no outline variant.
MAP = {
    "house": "home", "house.fill": "home",
    "person": "person", "person.fill": "person", "person.2": "people",
    "person.circle": "account-circle", "person.crop.circle": "account-circle",
    "gear": "settings", "gearshape": "settings",
    "magnifyingglass": "search",
    "plus": "add", "minus": "remove", "xmark": "close",
    "xmark.circle": "cancel", "checkmark": "check", "checkmark.circle": "check-circle",
    "star": "star-border", "star.fill": "star",
    "heart": "favorite-border", "heart.fill": "favorite",
    "trash": "delete", "pencil": "edit", "square.and.pencil": "edit-note",
    "square.and.arrow.up": "ios-share",
    "bell": "notifications-none", "bell.fill": "notifications", "bell.slash": "notifications-off",
    "envelope": "mail-outline", "message": "chat-bubble-outline", "bubble.left": "chat-bubble-outline",
    "phone": "call", "camera": "photo-camera", "photo": "image",
    "cart": "shopping-cart", "bag": "shopping-bag",
    "creditcard": "credit-card", "dollarsign.circle": "monetization-on", "banknote": "payments",
    "building.columns": "account-balance", "wallet.pass": "account-balance-wallet",
    "arrow.up.right": "north-east", "arrow.down.left": "south-west",
    "arrow.left.arrow.right": "swap-horiz", "arrow.up.arrow.down": "swap-vert",
    "arrow.right": "arrow-forward", "arrow.left": "arrow-back",
    "arrow.up": "arrow-upward", "arrow.down": "arrow-downward",
    "arrow.clockwise": "refresh",
    "chevron.right": "chevron-right", "chevron.left": "chevron-left",
    "chevron.down": "expand-more", "chevron.up": "expand-less",
    "list.bullet": "list", "calendar": "calendar-today", "clock": "schedule",
    "lock": "lock-outline", "lock.fill": "lock", "lock.open": "lock-open",
    "eye": "visibility", "eye.slash": "visibility-off",
    "info.circle": "info-outline", "exclamationmark.triangle": "warning-amber",
    "exclamationmark.circle": "error-outline", "questionmark.circle": "help-outline",
    "location": "location-on", "map": "map", "globe": "public", "link": "link",
    "doc": "description", "folder": "folder", "paperplane": "send",
    "bookmark": "bookmark-border", "bookmark.fill": "bookmark", "flag": "flag", "gift": "card-giftcard", "tag": "local-offer",
    "chart.bar": "bar-chart", "chart.pie": "pie-chart", "wifi": "wifi", "qrcode": "qr-code",
    "faceid": "face", "play": "play-arrow", "pause": "pause", "stop": "stop",
    "play.fill": "play-arrow", "pause.fill": "pause", "stop.fill": "stop",
    "play.circle": "play-circle-outline", "play.circle.fill": "play-circle-filled",
    "pause.circle": "pause-circle-outline", "pause.circle.fill": "pause-circle-filled",
    "play.rectangle": "smart-display", "play.rectangle.fill": "smart-display",
    "video": "videocam", "video.fill": "videocam",
    "newspaper": "newspaper", "newspaper.fill": "newspaper", "doc.text": "article",
    "music.note": "music-note", "speaker.wave.2": "volume-up",
    "sun.max": "wb-sunny", "moon": "dark-mode", "ellipsis": "more-horiz",
    "sunrise": "wb-twilight", "sunset": "wb-twilight", "cloud": "cloud-queue", "cloud.fill": "cloud",
    "cloud.sun": "wb-cloudy", "cloud.drizzle": "grain", "cloud.rain": "water-drop",
    "cloud.snow": "cloudy-snowing", "snowflake": "ac-unit", "cloud.bolt": "thunderstorm",
    "cloud.fog": "foggy", "umbrella": "umbrella", "wifi.slash": "wifi-off",
    "arrow.uturn.backward": "undo", "arrow.uturn.forward": "redo",
    "arrow.counterclockwise": "replay", "repeat": "repeat", "mappin": "place",
    "fork.knife": "restaurant", "cup.and.saucer": "local-cafe", "car": "directions-car", "bus": "directions-bus",
    "fuelpump": "local-gas-station", "figure.walk": "directions-walk", "cross.case": "medical-services", "book": "menu-book",
    "graduationcap": "school", "leaf": "eco", "bolt": "bolt", "drop": "water-drop", "lightbulb": "lightbulb-outline",
    "film": "movie", "tshirt": "checkroom", "gamecontroller": "sports-esports", "pawprint": "pets", "target": "gps-fixed",
    "paintpalette": "palette", "chart.line.uptrend.xyaxis": "trending-up", "hand.raised": "pan-tool", "backward.fill": "fast-rewind",
    "forward.fill": "fast-forward", "line.3.horizontal": "drag-handle", "iphone": "smartphone",
    "camera.fill": "photo-camera", "arrow.triangle.2.circlepath": "sync",
    "paintbrush": "brush", "scribble": "gesture", "textformat": "text-fields",
    "face.smiling": "emoji-emotions", "sparkles": "auto-awesome", "text.alignleft": "notes",
    "airplane": "flight", "archivebox": "archive", "bubble.left.and.bubble.right": "forum",
    "circle": "radio-button-unchecked", "checkmark.circle.fill": "check-circle",
    "square.grid.3x3": "apps", "square.grid.3x3.fill": "apps",
    "square.grid.2x2": "grid-view", "slider.horizontal.3": "tune",
}

ROOT = pathlib.Path(__file__).resolve().parents[2]


def paths(font_path, map_path):
    font = TTFont(font_path)
    glyphs = json.load(open(map_path))
    cmap = font.getBestCmap()
    glyph_set = font.getGlyphSet()
    upm = font["head"].unitsPerEm
    ascent = font["hhea"].ascent
    k = 24 / upm
    out, missing = {}, []
    for sf, material in MAP.items():
        code = glyphs.get(material)
        if code is None or code not in cmap:
            missing.append(f"{sf} -> {material}")
            continue
        pen = SVGPathPen(glyph_set, ntos=lambda v: f"{round(v, 2):g}")
        # Font units, y up, to a 24x24 box, y down.
        glyph_set[cmap[code]].draw(TransformPen(pen, (k, 0, 0, -k, 0, ascent * k)))
        out[sf] = pen.getCommands()
    if missing:
        sys.exit("not in the font: " + ", ".join(missing))
    return out


def kotlin(table):
    rows = "\n".join(f'        "{k}" to "{v}",' for k, v in sorted(table.items()))
    return f"""// Generated by tools/icons/gen.py: don't edit. Material Icons paths
// (Apache License 2.0, see NOTICE) keyed by the SF Symbol names Twila uses.
package dev.twila

/** `Icon` names (SF Symbols) to 24x24 SVG path data. */
internal object Icons {{
    val PATHS: Map<String, String> = mapOf(
{rows}
    )
}}
"""


def web(table):
    rows = "\n".join(f'  "{k}": "{v}",' for k, v in sorted(table.items()))
    return f"// icons:begin (generated by tools/icons/gen.py)\nconst ICON_PATHS = {{\n{rows}\n}};\n// icons:end"


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    table = paths(sys.argv[1], sys.argv[2])
    (ROOT / "hosts/android/twila/src/main/java/dev/twila/Icons.kt").write_text(kotlin(table))
    html = ROOT / "crates/twila-cli/src/web.html"
    s = html.read_text()
    start, end = s.index("// icons:begin"), s.index("// icons:end") + len("// icons:end")
    html.write_text(s[:start] + web(table) + s[end:])
    print(f"{len(table)} icons")


if __name__ == "__main__":
    main()
