#!/usr/bin/env python3
"""The showcase apps' icons, logos and store art, drawn as SVG and turned
into PNGs with rsvg-convert (brew install librsvg). Run from anywhere:

    python3 showcase/make-art.py

For each app it writes:
  <app>/assets/icon.png         1024 x 1024, the home screen icon (twila.toml `icon`)
  <app>/assets/logo.png         1024 x 1024, transparent mark for light backgrounds
                                (twila.toml `logo`: the splash screen and adaptive icon)
  <app>/assets/logo~dark.png    its twin for dark mode (ADR-047)
  <app>/store/icon-512.png      Google Play's hi-res icon
  <app>/store/feature-graphic.png  Google Play's 1024 x 500 feature graphic
"""

import os
import subprocess
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))


def jotter(page, fold, ink):
    return f"""
  <path d="M292 176h352l152 152v472a48 48 0 0 1-48 48H292a48 48 0 0 1-48-48V224a48 48 0 0 1 48-48z" fill="{page}"/>
  <path d="M644 176v104a48 48 0 0 0 48 48h104z" fill="{fold}"/>
  <rect x="332" y="420" width="360" height="40" rx="20" fill="{ink}"/>
  <rect x="332" y="520" width="360" height="40" rx="20" fill="{ink}"/>
  <rect x="332" y="620" width="232" height="40" rx="20" fill="{ink}"/>"""


def dodge(ship, rock, crater):
    return f"""
  <circle cx="690" cy="300" r="128" fill="{rock}"/>
  <circle cx="650" cy="260" r="30" fill="{crater}"/>
  <circle cx="735" cy="345" r="22" fill="{crater}"/>
  <circle cx="725" cy="245" r="14" fill="{crater}"/>
  <path d="M400 330 L560 800 L400 720 L240 800 Z" fill="{ship}"/>
  <path d="M400 470 L440 600 L360 600 Z" fill="{crater}"/>"""


def till(paper, ink, tick):
    return f"""
  <path d="M296 160h432v680l-54-36-54 36-54-36-54 36-54-36-54 36-54-36-54 36z" fill="{paper}"/>
  <rect x="356" y="250" width="312" height="34" rx="17" fill="{ink}"/>
  <rect x="356" y="330" width="220" height="34" rx="17" fill="{ink}"/>
  <circle cx="512" cy="580" r="120" fill="{tick}"/>
  <path d="M456 580l40 40 76-84" fill="none" stroke="{paper}" stroke-width="34" stroke-linecap="round" stroke-linejoin="round"/>"""


APPS = {
    "jotter": {
        "name": "Jotter",
        "tagline": "Notes that stay on your phone",
        "bg": "#FBF7F0",
        "fg": "#1F1A14",
        "light": jotter("#B4532A", "#8A3C1C", "#FBF7F0"),
        "dark": jotter("#F0A27A", "#C97C55", "#16130F"),
    },
    "dodge": {
        "name": "Rock Dodge",
        "tagline": "Tilt, dodge, beat your best",
        "bg": "#0B1020",
        "fg": "#F2F4FA",
        "light": dodge("#FF8A3D", "#8C93A8", "#5D6377"),
        "dark": dodge("#FFA366", "#A5ACC0", "#6E7489"),
    },
    "till": {
        "name": "Till",
        "tagline": "A checkout you can try",
        "bg": "#F5F6FA",
        "fg": "#121722",
        "light": till("#1F5EFF", "#FFFFFF", "#137A48"),
        "dark": till("#7FA2FF", "#0F1218", "#5BE49B"),
    },
}


def svg(body, w=1024, h=1024, bg=None, extra=""):
    back = f'<rect width="{w}" height="{h}" fill="{bg}"/>' if bg else ""
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{back}{body}{extra}</svg>'


def render(text, out, w, h):
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with tempfile.NamedTemporaryFile("w", suffix=".svg", delete=False) as f:
        f.write(text)
        src = f.name
    subprocess.run(["rsvg-convert", "-w", str(w), "-h", str(h), src, "-o", out], check=True)
    os.unlink(src)


for app, a in APPS.items():
    d = os.path.join(HERE, app)
    mark = a["light"]
    # The icon: the mark at 80% on the app's colour, so it survives the
    # launcher's mask.
    icon = svg(f'<g transform="translate(102 102) scale(0.8)">{mark}</g>', bg=a["bg"])
    render(icon, f"{d}/assets/icon.png", 1024, 1024)
    render(icon, f"{d}/store/icon-512.png", 512, 512)
    render(svg(a["light"]), f"{d}/assets/logo.png", 1024, 1024)
    render(svg(a["dark"]), f"{d}/assets/logo~dark.png", 1024, 1024)
    feature = svg(
        f'<g transform="translate(60 40) scale(0.41)">{mark}</g>',
        w=1024,
        h=500,
        bg=a["bg"],
        extra=f'<text x="520" y="235" font-family="Helvetica, Arial, sans-serif" font-size="72" font-weight="700" fill="{a["fg"]}">{a["name"]}</text>'
        f'<text x="522" y="310" font-family="Helvetica, Arial, sans-serif" font-size="36" fill="{a["fg"]}" opacity="0.75">{a["tagline"]}</text>',
    )
    render(feature, f"{d}/store/feature-graphic.png", 1024, 500)
    print(f"{app}: icon, logo, logo~dark, store art")
