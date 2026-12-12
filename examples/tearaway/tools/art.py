#!/usr/bin/env python3
"""Draws every picture in assets/: the day drawings, stickers, washi tape,
paper textures, the tray and the icon. All of it is made here, so change it
here: `python3 tools/art.py` (needs `rsvg-convert` and Pillow)."""
import math, pathlib, random, subprocess, tempfile
from PIL import Image, ImageFilter, ImageDraw, ImageChops

OUT = pathlib.Path(__file__).resolve().parents[1] / "assets"
INK, RED, BLUE, GREEN, GOLD, PINK, PLUM = "#2b2a2a", "#d8473a", "#4f7fb5", "#5c8f62", "#e3a93c", "#ec9aa6", "#7d5ba6"

# A dry brush: the line's edge is roughened, and its ink is uneven.
BRUSH = """<defs>
<filter id="b" x="-5%" y="-5%" width="110%" height="110%">
 <feTurbulence type="fractalNoise" baseFrequency="0.035" numOctaves="3" seed="{seed}" result="n"/>
 <feDisplacementMap in="SourceGraphic" in2="n" scale="11" xChannelSelector="R" yChannelSelector="G" result="d"/>
 <feTurbulence type="fractalNoise" baseFrequency="0.016 0.35" numOctaves="2" seed="{seed2}" result="s"/>
 <feColorMatrix in="s" type="matrix" values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 -5.5 4.1" result="m"/>
 <feComposite in="d" in2="m" operator="in"/>
</filter></defs>"""


def svg(body, w, h, seed=1, brush=True):
    f = ' filter="url(#b)"' if brush else ""
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">'
            + BRUSH.format(seed=seed, seed2=seed + 40) + f'<g{f} stroke-linecap="round" stroke-linejoin="round">{body}</g></svg>')


def render(markup, name, w, h=None):
    with tempfile.NamedTemporaryFile("w", suffix=".svg") as t:
        t.write(markup)
        t.flush()
        args = ["rsvg-convert", "-w", str(w)] + (["-h", str(h)] if h else []) + [t.name, "-o", str(OUT / name)]
        subprocess.run(args, check=True)
    return Image.open(OUT / name).convert("RGBA")


def line(d, c=INK, w=11, o=1):
    return f'<path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" opacity="{o}"/>'


def blob(d, c, o=0.85):
    return f'<path d="{d}" fill="{c}" opacity="{o}"/>'


def dot(x, y, r, c, o=0.9):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{c}" opacity="{o}"/>'


def at(x, y, s, body, turn=0):
    return f'<g transform="translate({x} {y}) rotate({turn}) scale({s})">{body}</g>'


# Things, each drawn around 0,0 and about 200 across.
def flower(c=RED, mid=GOLD, n=5):
    p = "".join(f'<ellipse cx="0" cy="-46" rx="27" ry="40" fill="{c}" opacity=".8" transform="rotate({i * 360 / n})"/>' for i in range(n))
    return line("M0 20 C10 80 -14 120 6 190", GREEN, 10) + line("M2 120 C40 92 66 96 84 74", GREEN, 13) + p + dot(0, 0, 19, mid)

def leaf(c=GREEN):
    return blob("M0 100 C-70 40 -60 -50 0 -100 C60 -50 70 40 0 100Z", c, .75) + line("M0 120 C-6 40 4 -20 0 -80", INK, 6)

def cup():
    return line("M-70 -30 C-66 70 -40 96 0 96 C40 96 66 70 70 -30Z", BLUE, 13) + line("M70 -8 C122 -14 116 58 56 54", BLUE, 11) + blob("M-58 -22 C-30 -8 30 -8 58 -22 L54 10 C20 20 -20 20 -54 10Z", "#8a5a3c", .8) + line("M-24 -62 C-38 -88 -8 -98 -22 -124", INK, 7, .6) + line("M16 -62 C2 -88 32 -98 18 -124", INK, 7, .6)

def fish(c=RED):
    return blob("M-100 0 C-50 -62 40 -56 78 0 C40 56 -50 62 -100 0Z", c, .78) + blob("M70 0 L128 -46 C112 -10 112 10 128 46Z", c, .78) + dot(-62, -10, 8, INK, 1) + line("M-30 -34 C-12 -8 -12 10 -30 36", INK, 6) + line("M6 -30 C18 -8 18 8 6 32", INK, 5, .6)

def mountain():
    return line("M-150 90 L-40 -80 L0 -20 L46 -96 L150 90", INK, 13) + blob("M-40 -80 L-66 -38 L-44 -46 L-26 -32 L-14 -42Z", "#9db7c9", .8) + blob("M46 -96 L18 -42 L44 -56 L62 -40 L76 -44Z", "#9db7c9", .8)

def sun(c=RED):
    r = "".join(line(f"M0 -74 L0 -108", c, 10) .replace("<path", f'<path transform="rotate({a})"') for a in range(0, 360, 45))
    return dot(0, 0, 50, c, .82) + r

def wave():
    return "".join(line(f"M-150 {y} C-120 {y-40} -90 {y-40} -60 {y} S0 {y+40} 30 {y} S 90 {y-40} 150 {y}", BLUE, 11, o) for y, o in ((-30, .9), (10, .7), (50, .5)))

def boat():
    return blob("M-92 30 L92 30 C76 80 50 88 0 88 C-50 88 -76 80 -92 30Z", RED, .8) + line("M0 28 L0 -108", INK, 10) + blob("M10 -100 C60 -70 78 -30 80 14 L10 14Z", "#e9dcc3", .95) + line("M10 -100 C60 -70 78 -30 80 14 L10 14", INK, 7)

def cat():
    return line("M-60 90 C-96 10 -60 -30 -56 -44 L-62 -100 L-26 -66 L22 -66 L58 -100 L54 -40 C62 -16 96 20 60 90Z", INK, 13) + dot(-22, -28, 7, INK, 1) + dot(22, -28, 7, INK, 1) + line("M-8 -8 L0 0 L8 -8 M0 0 L0 12", PINK, 7) + line("M62 84 C130 80 130 10 104 -10", INK, 13) + line("M-44 -10 L-92 -18 M-44 2 L-90 10 M44 -10 L92 -18 M44 2 L90 10", INK, 4)

def lemon():
    return blob("M-92 0 C-70 -66 60 -72 88 -4 L112 4 L90 20 C62 74 -66 68 -92 0Z", GOLD, .85) + line("M-60 -2 C-40 -34 10 -42 40 -32", "#fff3cf", 8, .9) + blob("M-92 0 C-130 -40 -96 -84 -60 -70 C-60 -40 -72 -16 -92 0Z", GREEN, .8)

def cherry():
    return line("M-40 40 C-30 -20 0 -60 40 -92 M44 46 C44 -10 42 -50 40 -92", GREEN, 8) + dot(-44, 66, 36, RED) + dot(46, 72, 36, RED) + blob("M40 -92 C70 -130 116 -110 120 -84 C92 -66 62 -70 40 -92Z", GREEN, .8) + line("M-58 54 C-54 46 -48 44 -42 44", "#fff", 6, .8)

def umbrella():
    return blob("M-110 10 C-100 -90 100 -90 110 10 C84 -14 62 -12 38 10 C18 -12 -18 -12 -38 10 C-62 -12 -84 -14 -110 10Z", RED, .82) + line("M0 -72 L0 84 C0 116 -44 116 -42 84", INK, 10) + line("M-70 -118 L-80 -96 M0 -130 L-8 -106 M74 -118 L64 -96", BLUE, 7)

def bike():
    ring = lambda x: f'<circle cx="{x}" cy="40" r="52" fill="none" stroke="{INK}" stroke-width="10"/>'
    return ring(-80) + ring(80) + line("M-80 40 L-34 -40 L50 -40 L0 40 L-80 40 M0 40 L-40 -56 M80 40 L44 -64 L72 -74", RED, 10) + line("M-60 -60 L-20 -60", INK, 13)

def book():
    return line("M0 60 C-40 30 -90 34 -120 44 L-120 -60 C-90 -70 -40 -72 0 -40 C40 -72 90 -70 120 -60 L120 44 C90 34 40 30 0 60 L0 -40", INK, 11) + line("M-94 -30 C-70 -36 -50 -32 -28 -20 M-94 0 C-70 -6 -50 -2 -28 10 M94 -30 C70 -36 50 -32 28 -20 M94 0 C70 -6 50 -2 28 10", BLUE, 6, .7)

def bird():
    return blob("M-80 20 C-70 -40 -10 -66 30 -40 C50 -70 92 -60 92 -30 L120 -18 L90 -8 C88 50 20 76 -24 58 L-120 78Z", BLUE, .8) + dot(70, -36, 6, INK, 1) + line("M-30 10 C0 -10 30 -4 44 14", INK, 7) + line("M6 62 L2 96 M28 56 L30 92", INK, 6)

def balloon():
    return blob("M0 40 C-90 0 -80 -120 0 -120 C80 -120 90 0 0 40Z", RED, .8) + line("M0 42 C-20 80 24 100 -4 150", INK, 5) + line("M-40 -70 C-34 -90 -22 -98 -10 -100", "#fff", 8, .7)

def sock():
    return line("M-30 -100 L40 -100 L40 20 C60 40 92 46 88 76 C84 104 40 100 10 92 C-30 80 -34 30 -30 -100Z", INK, 11) + line("M-26 -66 L36 -66 M-26 -36 L36 -36 M-26 -6 L36 -6", RED, 11, .85)

def melon():
    return blob("M-110 -30 A110 110 0 0 0 110 -30Z", GREEN, .85) + blob("M-90 -30 A90 90 0 0 0 90 -30Z", RED, .9) + "".join(dot(x, y, 5, INK, 1) for x, y in ((-46, -6), (0, 2), (46, -6), (-22, 30), (24, 30)))

def house():
    return line("M-84 86 L-84 -14 L0 -90 L84 -14 L84 86Z", INK, 12) + blob("M-104 -2 L0 -98 L104 -2 L84 6 L0 -70 L-84 6Z", RED, .8) + line("M-20 86 L-20 30 L20 30 L20 86", INK, 9) + line("M44 8 L60 8 L60 26 L44 26Z", BLUE, 8)

THINGS = dict(flower=flower, leaf=leaf, cup=cup, fish=fish, mountain=mountain, sun=sun, wave=wave, boat=boat, cat=cat,
              lemon=lemon, cherry=cherry, umbrella=umbrella, bike=bike, book=book, bird=bird, balloon=balloon, sock=sock, melon=melon, house=house)

# A day's drawing: things set round the number, which keeps the middle.
DAYS = [
    [(175, 300, 1.0, flower(), -8), (840, 640, .8, flower(PINK, RED), 10), (720, 690, .55, flower(GOLD, RED, 6), -6)],
    [(190, 420, 1.05, cup(), -6), (830, 660, .8, leaf(), 48)],
    [(820, 320, 1.0, fish(), -14), (190, 600, .85, fish(BLUE), 10), (215, 360, .5, fish(GOLD), -20)],
    [(800, 600, 1.15, mountain(), 0), (200, 330, .8, sun(), 0)],
    [(800, 560, 1.1, boat(), 4), (800, 700, .9, wave(), 0), (190, 340, .7, bird(), -8)],
    [(190, 500, 1.15, cat(), 0), (840, 330, .6, flower(PINK), 8)],
    [(190, 350, 1.0, lemon(), -16), (830, 640, .95, lemon(), 22)],
    [(820, 390, 1.1, cherry(), 6), (200, 620, .8, cherry(), -12)],
    [(810, 400, 1.1, umbrella(), 12), (200, 620, .7, wave(), 0)],
    [(790, 640, 1.05, bike(), 0), (190, 330, .8, leaf(), -24)],
    [(200, 440, 1.0, book(), -10), (840, 630, .8, cup(), 6)],
    [(190, 360, 1.0, bird(), -6), (830, 620, .8, bird(), 8), (820, 380, .6, leaf(), 60)],
    [(830, 380, 1.05, balloon(), 8), (190, 460, .85, balloon(), -10)],
    [(190, 400, .95, sock(), -14), (840, 620, .95, sock(), 12)],
    [(190, 420, 1.0, melon(), -14), (830, 640, .9, sun(GOLD), 0)],
    [(810, 600, 1.1, house(), 0), (190, 360, .7, sun(), 0), (190, 640, .6, flower(), 0)],
]


def days():
    for i, things in enumerate(DAYS):
        body = "".join(at(x, y, s * 1.3, b, t) for x, y, s, b, t in things)
        big = render(svg(body, 1000, 950, seed=i * 7 + 3), f"day-{i}.png", 1000)
        big.resize((160, 152), Image.LANCZOS).save(OUT / f"day-{i}-small.png")


def die_cut(im, edge, pad):
    """White edge and all, as a cut sticker."""
    big = Image.new("RGBA", (im.width + pad * 2, im.height + pad * 2))
    big.alpha_composite(im, (pad, pad))
    solid = big.getchannel("A").point(lambda a: 255 if a > 40 else 0)
    solid = solid.filter(ImageFilter.MaxFilter(13))
    # Fill holes: what the outside can't reach is inside.
    hole = solid.copy()
    ImageDraw.floodfill(hole, (0, 0), 128)
    solid = hole.point(lambda a: 0 if a == 128 else 255)
    mask = solid.filter(ImageFilter.GaussianBlur(edge)).point(lambda a: 255 if a > 14 else 0).filter(ImageFilter.GaussianBlur(1.5))
    out = Image.new("RGBA", big.size, (255, 255, 255, 0))
    out.paste((255, 255, 255, 255), mask=mask)
    out.alpha_composite(big)
    return out.crop(out.getbbox())


STICKERS = ["cat", "cup", "fish", "cherry", "boat", "umbrella", "lemon", "bike", "balloon", "book", "melon", "house"]


def stickers():
    for i, name in enumerate(STICKERS):
        im = render(svg(at(180, 180, 1.0, THINGS[name]()), 360, 360, seed=i + 60), f"sticker-{name}.png", 420)
        die_cut(im, 7, 40).save(OUT / f"sticker-{name}.png")


def washi():
    """Strips of tape: 800 by 80, ends torn."""
    w, h = 800, 80
    random.seed(4)
    def base(c): return f'<rect width="{w}" height="{h}" fill="{c}"/>'
    styles = {
        "rose": base("#d8577c") + "".join(f'<circle cx="{random.random()*w}" cy="{random.random()*h}" r="{random.random()*2+.6}" fill="#fff" opacity=".35"/>' for _ in range(900)),
        "gingham": base("#f6efe2") + "".join(f'<rect x="{x}" width="20" height="{h}" fill="#5c8f62" opacity=".42"/>' for x in range(0, w, 40)) + "".join(f'<rect y="{y}" width="{w}" height="20" fill="#5c8f62" opacity=".42"/>' for y in (0, 40)),
        "petals": base("#b9b4c4") + "".join(f'<ellipse rx="7" ry="4" fill="#f5d2cf" transform="translate({random.random()*w} {random.random()*h}) rotate({random.random()*180})"/>' for _ in range(120)),
        "kraft": base("#c29a6b") + "".join(f'<path d="M{x} {y} l{random.random()*26} {random.random()*4-2}" stroke="#8a6740" stroke-width="1" opacity=".5"/>' for x, y in ((random.random()*w, random.random()*h) for _ in range(420))),
        "stripe": base("#f3ead7") + "".join(f'<path d="M{x} {h} L{x+40} 0 l18 0 L{x+18} {h}Z" fill="#d8473a" opacity=".85"/>' for x in range(-60, w, 44)),
        "sea": base("#4f7fb5") + "".join(f'<path d="M{x} {y} q10 -12 20 0 t20 0" stroke="#fff" stroke-width="3" fill="none" opacity=".75"/>' for y in (22, 46, 70) for x in range(-20 + (y % 4) * 8, w, 50)),
        "dots": base("#e3a93c") + "".join(f'<circle cx="{x}" cy="{y}" r="6" fill="#fffaf0"/>' for y, o in ((16, 0), (40, 16), (64, 0)) for x in range(8 + o, w, 32)),
        "ink": base("#35343a") + "".join(f'<circle cx="{random.random()*w}" cy="{random.random()*h}" r="{random.random()*1.6+.6}" fill="#f5e7b8"/>' for _ in range(160)),
    }
    for name, body in styles.items():
        im = render(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}">{body}</svg>', f"washi-{name}.png", w)
        edge = Image.new("L", (w, h), 0)
        left = [(random.randint(0, 9), y) for y in range(0, h + 1, 5)]
        right = [(w - random.randint(0, 9), y) for y in range(h, -1, -5)]
        ImageDraw.Draw(edge).polygon(left + right, fill=236)
        im.putalpha(ImageChops.multiply(im.getchannel("A"), edge))
        im.save(OUT / f"washi-{name}.png")


def papers():
    """Textures laid over the paper's colour: 1000 by 950."""
    w, h = 1000, 950
    grain = '<filter id="g"><feTurbulence type="fractalNoise" baseFrequency=".8" numOctaves="3" seed="3"/><feColorMatrix type="matrix" values="0 0 0 0 .35  0 0 0 0 .32  0 0 0 0 .28  0 0 0 .34 -.13"/></filter><rect width="1000" height="950" filter="url(#g)"/>'
    ink = 'stroke="#5f6b7a" stroke-opacity=".2" stroke-width="2"'
    kinds = {
        "plain": "",
        "lined": "".join(f'<path d="M0 {y} H1000" {ink}/>' for y in range(150, 940, 74)),
        "grid": "".join(f'<path d="M0 {y} H1000" {ink}/>' for y in range(50, 950, 50)) + "".join(f'<path d="M{x} 0 V950" {ink}/>' for x in range(50, 1000, 50)),
        "dots": "".join(f'<circle cx="{x}" cy="{y}" r="3.4" fill="#5f6b7a" opacity=".3"/>' for x in range(50, 1000, 50) for y in range(50, 950, 50)),
    }
    for name, body in kinds.items():
        render(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}">{grain}{body}</svg>', f"paper-{name}.png", w)


def tray():
    render('''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000"><defs>
<linearGradient id="w" x2="0" y2="1"><stop stop-color="#eed3a5"/><stop offset="1" stop-color="#d7ad74"/></linearGradient>
<linearGradient id="f" x2="0" y2="1"><stop stop-color="#cfa266"/><stop offset="1" stop-color="#b98748"/></linearGradient>
<filter id="t"><feTurbulence type="fractalNoise" baseFrequency=".004 .09" numOctaves="4" seed="8"/><feColorMatrix type="matrix" values="0 0 0 0 .45  0 0 0 0 .27  0 0 0 0 .1  0 0 0 .7 -.24"/><feComposite in2="SourceGraphic" operator="in"/></filter></defs>
<rect x="20" y="60" width="960" height="920" rx="56" fill="url(#f)"/><rect x="20" y="20" width="960" height="900" rx="56" fill="url(#w)"/>
<rect x="20" y="20" width="960" height="900" rx="56" filter="url(#t)" opacity=".8"/>
<rect x="76" y="76" width="848" height="788" rx="26" fill="#c69a5f"/><rect x="76" y="100" width="848" height="764" rx="26" fill="#e2bd86"/>
<rect x="76" y="100" width="848" height="764" rx="26" filter="url(#t)" opacity=".55"/></svg>''', "tray.png", 1000)


def washi_frame():
    """The metal window of the washi maker: 420 by 900, see-through where the tape is."""
    screws = "".join(f'<circle cx="{x}" cy="{y}" r="15" fill="#cfd2d6" stroke="#6d7278" stroke-width="3"/><path d="M{x-8} {y-6} L{x+8} {y+6}" stroke="#6d7278" stroke-width="4"/>' for x in (46, 374) for y in (46, 854))
    render(f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 420 900"><defs><linearGradient id="m" x2="1" y2="1"><stop stop-color="#f5f6f7"/><stop offset=".45" stop-color="#b9bdc2"/><stop offset=".6" stop-color="#eceef0"/><stop offset="1" stop-color="#9da2a8"/></linearGradient></defs>
<path fill-rule="evenodd" d="M60 4 H360 L416 60 V840 L360 896 H60 L4 840 V60Z M112 150 H308 V750 H112Z" fill="url(#m)" stroke="#767b81" stroke-width="5"/>
<rect x="112" y="150" width="196" height="600" fill="none" stroke="#4c5056" stroke-width="7"/>{screws}</svg>''', "washi-frame.png", 420)


def icon():
    num = '<text x="512" y="706" font-family="Instrument Serif, Didot, Georgia" font-size="470" text-anchor="middle" fill="#1d1c1b">14</text>'
    body = f'''<rect width="1024" height="1024" fill="#d8473a"/><rect x="182" y="252" width="660" height="640" rx="54" fill="#a92f25"/>
<rect x="172" y="216" width="680" height="640" rx="54" fill="#e9e3d6"/><rect x="152" y="180" width="720" height="650" rx="54" fill="#fbf8f1"/>
<circle cx="392" cy="246" r="20" fill="#d8473a"/><circle cx="632" cy="246" r="20" fill="#d8473a"/>{num}'''
    im = render(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">{body}</svg>', "icon.png", 1024)
    im.convert("RGB").save(OUT / "icon.png")


def small():
    """The big textures in 64 colours: a sixth of the size, the same to the eye."""
    for name in ["paper-plain", "paper-lined", "paper-grid", "paper-dots", "tray"]:
        file = OUT / f"{name}.png"
        Image.open(file).convert("RGBA").quantize(64, method=2, dither=0).save(file, optimize=True)


if __name__ == "__main__":
    days(); stickers(); washi(); papers(); tray(); washi_frame(); icon(); small()
    print(len(list(OUT.glob("*.png"))), "pictures,", sum(p.stat().st_size for p in OUT.glob("*.png")) // 1024, "KB")
