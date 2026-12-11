# Dodge's art and sound, drawn in code so the repo needs no binary sources.
import zlib, struct, math, random, sys, wave
out = sys.argv[1]

def png(path, w, h, px):
    raw = b''.join(b'\x00' + bytes(px[y*w*4:(y+1)*w*4]) for y in range(h))
    def chunk(t, d): return struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d) & 0xffffffff)
    data = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b'')
    open(path, 'wb').write(data)

def canvas(w, h): return [0] * (w * h * 4)
def put(px, w, x, y, c, a=1.0):
    i = (y * w + x) * 4
    sa = c[3] / 255 * a
    da = px[i+3] / 255
    oa = sa + da * (1 - sa)
    if oa <= 0: return
    for k in range(3):
        px[i+k] = int((c[k] * sa + px[i+k] * da * (1 - sa)) / oa)
    px[i+3] = int(oa * 255)

def cover(f, x, y, ss=4):
    n = 0
    for j in range(ss):
        for i in range(ss):
            if f(x + (i + .5) / ss, y + (j + .5) / ss): n += 1
    return n / (ss * ss)

# Ship: 40 x 48, a dart with a cockpit and an engine glow.
W, H = 40, 48
px = canvas(W, H)
def inside_tri(x, y, ax, ay, bx, by, cx, cy):
    d = lambda x1, y1, x2, y2, x3, y3: (x1 - x3) * (y2 - y3) - (x2 - x3) * (y1 - y3)
    d1, d2, d3 = d(x, y, ax, ay, bx, by), d(x, y, bx, by, cx, cy), d(x, y, cx, cy, ax, ay)
    return not ((d1 < 0 or d2 < 0 or d3 < 0) and (d1 > 0 or d2 > 0 or d3 > 0))
for y in range(H):
    for x in range(W):
        a = cover(lambda u, v: inside_tri(u, v, 20, 1, 2, 42, 38, 42) and not inside_tri(u, v, 20, 34, 12, 43, 28, 43), x, y)
        if a: put(px, W, x, y, (232, 238, 255, 255), a)
        a = cover(lambda u, v: inside_tri(u, v, 20, 10, 15, 26, 25, 26), x, y)
        if a: put(px, W, x, y, (70, 170, 255, 255), a)
        a = cover(lambda u, v: (u - 20) ** 2 / 16 + (v - 44) ** 2 / 9 < 1, x, y)
        if a: put(px, W, x, y, (255, 150, 40, 255), a)
png(f'{out}/ship.png', W, H, px)

# The store's ships: the same dart in other colours.
for name, hull, glass in [('gold', (255, 210, 63), (150, 90, 10)), ('red', (240, 80, 60), (255, 220, 120))]:
    px = canvas(W, H)
    for y in range(H):
        for x in range(W):
            a = cover(lambda u, v: inside_tri(u, v, 20, 1, 2, 42, 38, 42) and not inside_tri(u, v, 20, 34, 12, 43, 28, 43), x, y)
            if a: put(px, W, x, y, hull + (255,), a)
            a = cover(lambda u, v: inside_tri(u, v, 20, 10, 15, 26, 25, 26), x, y)
            if a: put(px, W, x, y, glass + (255,), a)
            a = cover(lambda u, v: (u - 20) ** 2 / 16 + (v - 44) ** 2 / 9 < 1, x, y)
            if a: put(px, W, x, y, (255, 150, 40, 255), a)
    png(f'{out}/ship-{name}.png', W, H, px)

# Rock: 36 x 36, a lumpy grey disc with craters.
W = H = 36
px = canvas(W, H)
random.seed(4)
bumps = [random.uniform(-1.6, 1.6) for _ in range(9)]
def rock(u, v):
    dx, dy = u - 18, v - 18
    a = math.atan2(dy, dx)
    r = 15 + sum(b * math.cos((k + 2) * a + k) for k, b in enumerate(bumps)) / 3
    return dx * dx + dy * dy < r * r
for y in range(H):
    for x in range(W):
        a = cover(rock, x, y)
        if not a: continue
        shade = 1 - ((x - 12) ** 2 + (y - 12) ** 2) ** .5 / 40
        c = int(120 + 70 * shade)
        put(px, W, x, y, (c, c - 8, c - 18, 255), a)
for cx, cy, r in [(12, 14, 3.5), (23, 22, 4.5), (20, 10, 2)]:
    for y in range(H):
        for x in range(W):
            a = cover(lambda u, v: (u - cx) ** 2 + (v - cy) ** 2 < r * r, x, y)
            if a and px[(y * W + x) * 4 + 3]: put(px, W, x, y, (70, 64, 58, 200), a)
png(f'{out}/rock.png', W, H, px)

# Space: 360 x 640, a dark gradient with stars.
W, H = 360, 640
px = canvas(W, H)
for y in range(H):
    t = y / H
    c = (int(8 + 10 * t), int(10 + 6 * t), int(30 + 20 * t), 255)
    for x in range(W):
        i = (y * W + x) * 4
        px[i:i+4] = c
random.seed(9)
for _ in range(220):
    x, y = random.randrange(W), random.randrange(H)
    b = random.choice([120, 170, 230, 255])
    put(px, W, x, y, (b, b, 255, 255))
    if b == 255 and x + 1 < W: put(px, W, x + 1, y, (b, b, 255, 120))
png(f'{out}/space.png', W, H, px)

# Crash: 0.45 s of noise falling in pitch and loudness, 22.05 kHz mono.
rate = 22050
n = int(rate * 0.45)
random.seed(1)
samples, lp = [], 0.0
for i in range(n):
    t = i / n
    k = 0.15 + 0.6 * (1 - t)
    lp += k * (random.uniform(-1, 1) - lp)
    samples.append(int(max(-1, min(1, lp * 2.2 * (1 - t) ** 2)) * 30000))
w = wave.open(f'{out}/crash.wav', 'wb')
w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate)
w.writeframes(struct.pack(f'<{n}h', *samples))
w.close()
