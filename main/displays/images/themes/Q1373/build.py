#!/usr/bin/env python3
"""Draws the "Event Horizon" theme of the Q1373: a ray traced black hole
(blackhole.py) below vector panels (rendered by Chrome), dithered to RGB565.
Writes `Raw Images/` and the web UI's logos; `Converter Tool/convert_single.py` makes the C files
(`convert_single.py Q1373 "Raw Images/X.png" X`, in this directory). The
values are placed by `components/rust_core/src/display/horizon.rs`.
Needs numpy, scipy, Pillow and Chrome (CHROME: its command)."""
import os, subprocess, sys, tempfile
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter
import blackhole
from blackhole import render

HERE = os.path.dirname(os.path.abspath(__file__))
FONT = os.environ.get('THEME_FONT', os.path.join(HERE, '../../fonts_originals/OpenSans-Bold.ttf'))
CHROME = os.environ.get('CHROME', 'google-chrome')
W, H, Z = 320, 170, 4

# --- light: space, stars, the hole ------------------------------------------
def noise(seed, scales):
    rng = np.random.default_rng(seed); n = np.zeros((H, W))
    for s, k in scales:
        g = gaussian_filter(rng.standard_normal((H + 80, W + 80)), s)[40:-40, 40:-40]
        n += k * g / g.std()
    return n

def space(seed, nebula=1.0, stars=110):
    a, b = noise(seed, ((34, 1), (14, .5), (6, .2))), noise(seed + 1, ((40, 1), (16, .4)))
    base = np.array([.016, .012, .038])
    img = base + nebula * (np.clip(a, 0, 3)[..., None] * [.040, .008, .060] + np.clip(b, 0, 3)[..., None] * [.004, .022, .058])
    rng = np.random.default_rng(seed + 2)
    st = np.zeros((H, W, 3))
    for _ in range(stars):
        y, x = rng.integers(0, H), rng.integers(0, W)
        st[y, x] += rng.uniform(.12, .75) ** 1.3 * np.array([[1, .9, .8], [.75, .85, 1], [1, 1, 1]][rng.integers(3)])
    big = np.zeros_like(st)
    for _ in range(5):
        big[rng.integers(0, H), rng.integers(0, W)] = 1
    return img + st + gaussian_filter(big, (1.0, 1.0, 0)) * 3.2

def hole(bg, cx, cy, shadow, glow=1.0, dim=1.0, **kw):
    b = render(W, H, cx, cy, shadow, ss=3, **kw)
    # tame the approaching side, or it burns out to white
    c = b[..., :3] * dim
    g = gaussian_filter(c, (2.2, 2.2, 0)) * .30 + gaussian_filter(c, (11, 11, 0)) * .34 + gaussian_filter(c, (30, 30, 0)) * .30
    return bg * (1 - b[..., 3:]) + c + g * glow

# --- panels -------------------------------------------------------------------
GOLD, ORANGE, PINK, VIOLET, CYAN = '#ffd27a', '#ff9a2e', '#ff3d81', '#8a4dff', '#4de1ff'
DEFS = f'''<defs>
<linearGradient id="hot" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff0c4"/><stop offset=".4" stop-color="{ORANGE}"/><stop offset="1" stop-color="{PINK}"/></linearGradient>
<linearGradient id="glass" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2a1d4a" stop-opacity=".80"/><stop offset="1" stop-color="#0d0820" stop-opacity=".84"/></linearGradient>
<linearGradient id="edge" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#b79cff" stop-opacity=".75"/><stop offset=".5" stop-color="#6a4bb0" stop-opacity=".35"/><stop offset="1" stop-color="{PINK}" stop-opacity=".45"/></linearGradient>
<linearGradient id="bar" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="{ORANGE}"/><stop offset=".5" stop-color="{PINK}"/><stop offset="1" stop-color="{VIOLET}" stop-opacity="0"/></linearGradient>
<filter id="glow" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="2.2" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>
</defs>'''

def txt(x, y, s, size=7.5, fill='#b9a8e6', anchor='start', sp=.5, extra=''):
    return f'<text x="{x}" y="{y}" font-size="{size}" fill="{fill}" text-anchor="{anchor}" letter-spacing="{sp}" {extra}>{s}</text>'

def panel(x, y, w, h, cut=6, fill='url(#glass)', stroke='url(#edge)'):
    return (f'<path d="M{x+.5},{y+.5} H{x+w-cut-.5} L{x+w-.5},{y+cut+.5} V{y+h-.5} H{x+cut+.5} L{x+.5},{y+h-cut-.5} Z" '
            f'fill="{fill}" stroke="{stroke}" stroke-width="1"/>')

def tile(x, y, w, h, cap, accent, unit=''):
    s = panel(x, y, w, h) + f'<rect x="{x}" y="{y+4}" width="2" height="{h-14}" fill="{accent}"/>'
    s += txt(x + 7, y + 9.5, cap, 7.5, accent)
    if unit: s += txt(x + w - 9, y + 9.5, unit, 7.5, '#8f80b8', 'end', .2)
    return s

GLYPH = {'1': 'M.10,.24 L.50,0 V1', '3': 'M0,0 H1 L.46,.38 Q1,.40 1,.69 Q1,1 .50,1 Q.12,1 0,.80', '7': 'M0,0 H1 L.36,1'}
def digits(x, y, h, s='1373', w=.60, gap=.30, sw=None, stroke='url(#hot)', extra=''):
    out, sw = '', sw or h * .15
    import re
    for ch in s:
        sx = h * w
        def f(m): return m.group(0)
        d, t = '', re.findall(r'[MLHVQ]|[\d.]+', GLYPH[ch]); i = 0
        while i < len(t):
            c = t[i]; i += 1
            n = {'M': 2, 'L': 2, 'Q': 4, 'H': 1, 'V': 1}[c]; v = [float(q) for q in t[i:i + n]]; i += n
            if c == 'H': v = [x + v[0] * sx]
            elif c == 'V': v = [y + v[0] * h]
            else: v = [(x + q * sx) if k % 2 == 0 else (y + q * h) for k, q in enumerate(v)]
            d += c + ' '.join(f'{q:.2f}' for q in v) + ' '
        out += f'<path d="{d}" fill="none" stroke="{stroke}" stroke-width="{sw:.2f}" stroke-linejoin="bevel" {extra}/>'
        x += sx * (.62 if ch == '1' else 1) + h * gap
    return out

def qmark(cx, cy, r, sw=2):
    """The small Q: a dark disk, its ring and the accretion disk as the tail."""
    return (f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="#05020c" stroke="url(#hot)" stroke-width="{sw}"/>'
            f'<path d="M{cx-r*.45},{cy+r*.05} Q{cx+r*.5},{cy+r*.35} {cx+r*1.5},{cy+r*1.15}" fill="none" stroke="{GOLD}" stroke-width="{sw*.9}" stroke-linecap="round"/>')

def logo(x, y, h):
    return qmark(x + h * .5, y + h * .5, h * .46, h * .15) + digits(x + h * 1.32, y + h * .06, h * .88)

def top(title=None):
    s = '<rect width="320" height="19" fill="#07040f" opacity=".62"/><rect y="19" width="320" height="1" fill="url(#bar)" opacity=".9"/>'
    return s + (txt(8, 13.5, title, 10, '#ffe9c4', sp=1.4) if title else logo(7, 4, 11.5))

S = {}
def screen(name, light, svg): S[name] = (light, svg)

def make(only=None):
    # mining: the hash rate sits in the shadow
    def mining():
        l = hole(space(3), 72, 90, 42, incl=77, roll=-12, dim=.70)
        s = top() + txt(84, 97, 'GH/s', 9.5, GOLD, 'middle', 1)
        # symbols instead of captions: the fan and the temperature large,
        # the electrical values as a list
        s += panel(160, 23, 57, 61, 8) + fan(188.5, 42.5, 16) + txt(188.5, 79.5, 'RPM', 7, '#8f80b8', 'middle')
        s += panel(160, 87, 57, 53, 8) + thermometer(173.5, 93, 40) + txt(200, 130, '°C', 9.5, PINK, 'middle', 0)
        s += panel(221, 23, 95, 90, 8)
        for i, g in enumerate((plug, chip, ampere, bolt)):
            s += g(234, 35.5 + 21.5 * i)
            if i: s += f'<rect x="227" y="{24.5+21.5*i:.1f}" width="83" height="1" fill="#b79cff" opacity=".16"/>'
        s += panel(221, 116, 95, 24, 6) + gauge(234, 129.5) + txt(310, 131.5, 'J/TH', 8, '#8f80b8', 'end', 0)
        s += panel(160, 143, 156, 22, 6) + clock(172, 154)
        s += panel(6, 143, 134, 22, 6) + trophy(19, 154) + txt(133, 157, 'BEST DIFF', 7, '#8f80b8', 'end')
        return l, s
    def settings():
        l = hole(space(11), 246, 66, 38, incl=78, roll=14, dim=.68, seed=9)
        s = top('SETTINGS')
        for x, y, w, cap, col, u in ((6, 24, 70, 'CORE', CYAN, 'mV'), (80, 24, 70, 'FREQ', CYAN, 'MHz'), (6, 53, 70, 'FAN', '#b79cff', '%'),
                                     (80, 53, 70, 'BEST DIFF', GOLD, ''), (6, 82, 144, 'SHARES', ORANGE, 'ACC / REJ')):
            s += tile(x, y, w, 27, cap, col, u)
        s += txt(254, 74, 'GH/s', 9.5, GOLD, 'middle', 1)
        s += panel(6, 124, 308, 41, 9) + f'<rect x="6" y="130" width="2" height="22" fill="{PINK}"/>'
        s += txt(16, 138.5, 'POOL', 9, PINK, sp=1.2) + txt(258, 138.5, 'PORT', 8, '#8f80b8', 'end')
        return l, s
    def btc():
        l = hole(space(21), 236, 82, 47, incl=76, roll=13, dim=.72, seed=12)
        s = top('BITCOIN')
        s += tile(6, 24, 108, 38, 'HASHRATE', ORANGE, 'GH/s') + tile(6, 66, 66, 38, 'TEMP', PINK, '°C')
        s += f'<g filter="url(#glow)"><g transform="translate(232 62) rotate(13) scale(.98)">{BTC}</g></g>'
        s += '<rect y="112" width="320" height="58" fill="url(#fade)"/>'
        s += '<linearGradient id="fade" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#05020c" stop-opacity="0"/><stop offset=".45" stop-color="#05020c" stop-opacity=".72"/><stop offset="1" stop-color="#05020c" stop-opacity=".9"/></linearGradient>'
        s += txt(10, 118, 'PRICE USD', 8, GOLD, sp=1)
        return l, s
    def glob():
        l = space(31, 1.1, 90)
        s = top('NETWORK') + txt(314, 13.5, 'FEES sat/vB', 7.5, '#8f80b8', 'end') + globe(84, 74, 44)
        for x, cap, col in ((172, 'LOW', '#58e08a'), (221, 'MID', '#ffd24a'), (270, 'HIGH', '#ff5a5a')):
            s += panel(x, 24, 46, 27, 5, stroke=col) + txt(x + 23, 33, cap, 7, col, 'middle')
        for y, cap, col, u in ((55, 'DIFFICULTY', ORANGE, ''), (92, 'NETWORK HASHRATE', PINK, 'EH/s'), (129, 'BLOCK HEIGHT', GOLD, '')):
            s += tile(172, y, 144, 35, cap, col, u)
        s += panel(6, 129, 160, 35) + f'<rect x="6" y="133" width="2" height="21" fill="#b79cff"/>' + txt(13, 138.5, 'BLOCKS TO HALVING', 7.5, '#b79cff')
        return l, s
    def init():
        l = hole(space(41, 1.2, 150), 80, 76, 25, incl=76, roll=24, dim=.82, rout=9)
        s = f'<g filter="url(#glow)">{digits(139, 47, 54, sw=8)}</g>'
        s += txt(160, 142, 'DECENTRALIZING MINING TOGETHER', 9, '#ffe9c4', 'middle', 1.3) + '<rect x="60" y="150" width="200" height="1" fill="url(#mid)"/>'
        s += f'<linearGradient id="mid" x1="0" x2="1"><stop offset="0" stop-color="{VIOLET}" stop-opacity="0"/><stop offset=".5" stop-color="{ORANGE}"/><stop offset="1" stop-color="{VIOLET}" stop-opacity="0"/></linearGradient>'
        return l, s
    def splash():
        l = hole(space(51), 84, 92, 36, incl=77, roll=-12, dim=.72, seed=2)
        s = logo(10, 9, 24) + txt(310, 17, 'LOADING CONFIG', 7.5, '#8f80b8', 'end', 1)
        s += panel(214, 50, 98, 112, 10) + txt(263, 63, 'DONATIONS', 8, GOLD, 'middle', 1.2) + '<rect x="226" y="70" width="74" height="74" rx="2" fill="#fff"/>'
        s += txt(263, 155, 'bitcoin, thank you!', 6.8, '#b9a8e6', 'middle', .2)
        s += '<rect y="149" width="206" height="21" fill="#07040f" opacity=".55"/>' + txt(10, 162, 'Interface by @bitmaker', 7.5, '#b9a8e6', sp=.2)
        return l, s
    def portal():
        l = hole(space(61), 268, 92, 40, incl=77, roll=13, dim=.72, seed=7)
        s = top() + txt(312, 13.5, 'SETUP', 10, '#ffe9c4', 'end', 1.4)
        s += txt(10, 38, 'No connection to the configured Wi-Fi', 9, PINK, sp=.1)
        for n, y, t in ((1, 48, 'Join this Wi-Fi network'), (2, 108, 'Open in your browser')):
            s += panel(8, y, 196, 54, 9) + f'<circle cx="23" cy="{y+15}" r="8" fill="url(#hot)"/>' + txt(23, y + 18.6, n, 10, '#14081e', 'middle', 0) + txt(37, y + 18.5, t, 9, '#ffe9c4', sp=.1)
        s += txt(37, 146, 'http://192.168.4.1', 13, '#ffffff', sp=0)
        for i, r in enumerate((6, 12, 18)):
            s += f'<path d="M{268-r*.8},{82-r*.62} A{r*1.02},{r*1.02} 0 0 1 {268+r*.8},{82-r*.62}" fill="none" stroke="{GOLD}" stroke-width="3" stroke-linecap="round" opacity="{1-.18*i}"/>'
        return l, s + f'<circle cx="268" cy="84" r="2.6" fill="{GOLD}"/>'
    for n, f in dict(initscreen2=init, splashscreen2=splash, portalscreen=portal, miningscreen2=mining, settingsscreen=settings, btcscreen=btc, globalStats=glob).items():
        if not only or n in only: S[n] = f()

# --- symbols of the mining screen, by their center --------------------------------
def at(x, y, body, color, sw=1.5):
    return (f'<g transform="translate({x} {y})" fill="none" stroke="{color}" stroke-width="{sw}" '
            f'stroke-linecap="round" stroke-linejoin="round">{body}</g>')

def fan(x, y, r):
    blade = f'M0,0 C{-r*.12:.2f},{-r*.42:.2f} {-r*.30:.2f},{-r*.62:.2f} {-r*.02:.2f},{-r*.80:.2f} C{r*.42:.2f},{-r*.86:.2f} {r*.58:.2f},{-r*.44:.2f} 0,0 Z'
    b = ''.join(f'<path d="{blade}" fill="{CYAN}" stroke="none" transform="rotate({72*i+10})"/>' for i in range(5))
    return at(x, y, f'<circle r="{r}" fill="#0a1a2e" fill-opacity=".7"/>{b}<circle r="{r*.21:.2f}" fill="#0b0719" stroke-width="1.4"/>', CYAN, 1.6)

def thermometer(x, y, h):
    """From its top; the mercury is part of the image, not the value."""
    r, w, cy = 7, 3.6, h - 7
    d = f'M{-w},{cy-r*.86:.1f} V{w} A{w},{w} 0 0 1 {w},{w} V{cy-r*.86:.1f} A{r},{r} 0 1 1 {-w},{cy-r*.86:.1f} Z'
    return at(x, y, f'<path d="{d}" fill="#0b0719" fill-opacity=".7"/><path d="M0,{h*.30:.1f} V{cy}" stroke="url(#merc)" stroke-width="3.4"/><circle cy="{cy}" r="4.4" fill="{PINK}" stroke="none"/>'
              f'<linearGradient id="merc" gradientUnits="userSpaceOnUse" x1="0" y1="{h*.3:.1f}" x2="0" y2="{cy}"><stop offset="0" stop-color="{ORANGE}"/><stop offset="1" stop-color="{PINK}"/></linearGradient>', '#ffe9c4', 1.4)

def plug(x, y):
    return at(x, y, f'<path d="M-2.6,-7 V-3.4 M2.6,-7 V-3.4"/><path d="M-5,-3.2 H5 V-.6 A5,4.6 0 0 1 -5,-.6 Z" fill="{CYAN}"/><path d="M0,4 V7.2"/>', CYAN, 1.7)

def chip(x, y):
    pins = ''.join(f'M{q},-7 V-4.6 M{q},7 V4.6 M-7,{q} H-4.6 M7,{q} H4.6 ' for q in (-2.4, 2.4))
    return at(x, y, f'<path d="{pins}" stroke-width="1.4"/><rect x="-4.6" y="-4.6" width="9.2" height="9.2" rx="1"/><rect x="-1.7" y="-1.7" width="3.4" height="3.4" fill="{CYAN}" stroke="none"/>', CYAN, 1.5)

def ampere(x, y):
    return at(x, y, '<circle r="6.6"/><path d="M-2.7,3.2 L0,-3.6 L2.7,3.2 M-1.7,1.1 H1.7" stroke-width="1.4"/>', GOLD, 1.5)

def bolt(x, y):
    return at(x, y, f'<path d="M1.8,-7.4 L-4.6,1 H-.6 L-1.8,7.4 L4.6,-1.4 H.6 Z" fill="{ORANGE}"/>', ORANGE, .8)

def gauge(x, y):
    return at(x, y, f'<path d="M-6.2,3.4 A6.9,6.9 0 1 1 6.2,3.4"/><path d="M0,.4 L3.4,-3.4" stroke-width="1.7"/><circle cy=".4" r="1.5" fill="#58e08a" stroke="none"/>', '#58e08a', 1.7)

def clock(x, y):
    return at(x, y, '<circle r="6.4"/><path d="M0,-3.6 V.3 L2.7,1.9" stroke-width="1.4"/>', '#b79cff', 1.5)

def trophy(x, y):
    return at(x, y, f'<path d="M-3.8,-6.6 H3.8 V-2.6 A3.8,4 0 0 1 -3.8,-2.6 Z" fill="{GOLD}"/><path d="M-4,-5 H-6.6 A3,3.4 0 0 0 -3.6,-1.4 M4,-5 H6.6 A3,3.4 0 0 1 3.6,-1.4" stroke-width="1.2"/><path d="M0,1.4 V4.6 M-3.4,6.2 H3.4" stroke-width="1.9"/>', GOLD, 1.2)

BTC = f'''<g fill="none" stroke="url(#hot)" stroke-width="7.2"><path d="M-10,-21 V21 M-19,-21 H4 Q15,-21 15,-11 Q15,-1 4,-1 H-10 M4,-1 Q18,-1 18,10 Q18,21 5,21 H-19"/><path stroke-width="5.6" d="M-5,-31 V-20 M6,-31 V-20 M-5,20 V31 M6,20 V31"/></g>'''

def globe(cx, cy, r):
    """A globe of dots (Fibonacci lattice) with network arcs."""
    lon0, tilt = .6, .42
    def proj(la, lo):
        x, y, z = np.cos(la) * np.sin(lo - lon0), np.sin(la), np.cos(la) * np.cos(lo - lon0)
        return cx + r * x, cy - r * (y * np.cos(tilt) - z * np.sin(tilt)), y * np.sin(tilt) + z * np.cos(tilt)
    land = noise(77, ((9, 1), (4, .5)))
    s = f'<radialGradient id="gl" cx=".32" cy=".3" r=".8"><stop offset="0" stop-color="#34206a"/><stop offset=".7" stop-color="#120a2c"/><stop offset="1" stop-color="#0a0518"/></radialGradient><radialGradient id="halo"><stop offset=".78" stop-color="{VIOLET}" stop-opacity=".55"/><stop offset="1" stop-color="{VIOLET}" stop-opacity="0"/></radialGradient>'
    s += f'<circle cx="{cx}" cy="{cy}" r="{r*1.26}" fill="url(#halo)"/><circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#gl)" stroke="#a586ff" stroke-width="1"/>'
    n = 1100; jit = np.random.default_rng(8).normal(0, .016, (n, 2))
    for i in range(n):
        la, lo = np.arcsin(1 - 2 * (i + .5) / n) + jit[i, 0], i * 2.399963 + jit[i, 1]
        x, y, z = proj(la, lo)
        if z < .06: continue
        on = land[int((la / np.pi + .5) * (H - 1)), int((lo / 6.2832 % 1) * (W - 1))] > .35
        s += f'<circle cx="{x:.2f}" cy="{y:.2f}" r="{(.95 if on else .5)*(.5+.5*z):.2f}" fill="{ORANGE if on else "#7a5fd0"}" opacity="{(.95 if on else .55)*(.35+.65*z):.2f}"/>'
    # cities by (latitude, longitude) and great arcs between neighbours
    pts = [proj(la, lon0 + lo)[:2] for la, lo in ((.62, -.95), (.80, -.10), (.45, .62), (.05, .98), (-.22, .28), (.12, -.38), (-.38, -.62))]
    for a, b in ((0, 1), (1, 2), (2, 3), (3, 4), (4, 6), (6, 0), (5, 1), (5, 4)):
        (x1, y1), (x2, y2) = pts[a], pts[b]; mx, my = (x1 + x2) / 2 - cx, (y1 + y2) / 2 - cy
        l = max(np.hypot(mx, my), 1); up = .42 * np.hypot(x2 - x1, y2 - y1)
        s += f'<path d="M{x1:.1f},{y1:.1f} Q{cx+mx+mx/l*up:.1f},{cy+my+my/l*up:.1f} {x2:.1f},{y2:.1f}" fill="none" stroke="{ORANGE}" stroke-width="1" opacity=".9"/>'
    for x, y in pts: s += f'<circle cx="{x:.1f}" cy="{y:.1f}" r="3.4" fill="{ORANGE}" opacity=".35"/><circle cx="{x:.1f}" cy="{y:.1f}" r="1.5" fill="#fff3d6"/>'
    return s

def chrome(svg):
    """SVG -> premultiplied RGBA float, Z times supersampled."""
    with tempfile.TemporaryDirectory(dir=HERE) as d:
        with open(f'{d}/a.html', 'w') as f:
            f.write(f'<style>@font-face{{font-family:T;src:url("file://{os.path.abspath(FONT)}")}}*{{margin:0;padding:0}}body{{background:transparent}}svg{{display:block}}text{{font-family:T;font-weight:normal}}</style><svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}">{DEFS}{svg}</svg>')
        subprocess.run([CHROME, '--headless=new', '--disable-gpu', '--hide-scrollbars', f'--user-data-dir={d}/p', '--allow-file-access-from-files', '--default-background-color=00000000',
                        f'--force-device-scale-factor={Z}', '--window-size=640,400', '--virtual-time-budget=1500', f'--screenshot={d}/a.png', f'file://{d}/a.html'], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        a = np.asarray(Image.open(f'{d}/a.png').convert('RGBA'), float)[:H * Z, :W * Z] / 255
    a[..., :3] *= a[..., 3:]
    return a.reshape(H, Z, W, Z, 4).mean((1, 3))

def dither565(img, seed=0):
    """To the panel's RGB565 with triangular noise, so gradients do not band.
    Black stays black."""
    rng = np.random.default_rng(seed); lv = np.array([31, 63, 31.])
    n = (rng.random(img.shape) + rng.random(img.shape) - 1) * .5
    q = np.clip(np.round(np.clip(img, 0, 1) * lv + n * (img > .004)), 0, lv).astype(int)
    return np.stack([q[..., 0] << 3 | q[..., 0] >> 2, q[..., 1] << 2 | q[..., 1] >> 4, q[..., 2] << 3 | q[..., 2] >> 2], -1).astype(np.uint8)

# the network icons of the mining screen, 14x14 with alpha
_I = 'fill="none" stroke="#ffe9c4" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"'
ICONS = {
    'wifi': f'<path {_I} d="M1.2,5.4 A8.2,8.2 0 0 1 12.8,5.4 M3.7,8.2 A4.7,4.7 0 0 1 10.3,8.2"/><circle cx="7" cy="11.2" r="1.5" fill="#ffe9c4"/>',
    'eth': f'<path {_I} d="M7,5 V7.5 M2.7,9.5 V7.5 H11.3 V9.5"/><g fill="#ffe9c4"><rect x="4.7" y="1" width="4.6" height="4"/><rect x=".6" y="9.4" width="4.4" height="3.8"/><rect x="9" y="9.4" width="4.4" height="3.8"/></g>',
    'can': f'<path {_I} d="M1,4.6 H13 M1,9.4 H13"/><g fill="#ffe9c4"><circle cx="4.4" cy="4.6" r="2.1"/><circle cx="9.6" cy="9.4" r="2.1"/></g>',
}

def icon(name):
    o = chrome(ICONS[name])[:14, :14]
    a = o[..., 3:]
    rgb = np.where(a > 0, o[..., :3] / np.maximum(a, 1e-6), 0)
    Image.fromarray((np.concatenate([rgb, a], -1).clip(0, 1) * 255).round().astype(np.uint8), 'RGBA').save(os.path.join(HERE, 'Raw Images', name + '.png'))

# the logo in the web UI's header (`<device>_dark.png`, `<device>_light.png`)
ASSETS = os.path.join(HERE, '../../../../http_server/axe-os/src/assets')
LOGOS = {'web_dark': 'Q1373_dark.png', 'web_light': 'Q1373_light.png'}

def web_logo(name):
    """The start screen's logo with alpha, shown 40 px high. On a light
    background light cannot be added, so that one gets darker colors."""
    global W, H, DEFS
    W, H, light = 336, 104, name == 'web_light'
    if light:
        blackhole.RAMP = np.array([[0, .36, .10, .62], [.3, .72, .06, .50], [.55, .93, .20, .22], [.8, .96, .42, .04], [1, .98, .56, .06]])
        DEFS = DEFS.replace('#fff0c4', '#ff8a00').replace(f'stop-color="{ORANGE}"/><stop offset="1" stop-color="{PINK}"', 'stop-color="#f4512c"/><stop offset="1" stop-color="#b0128a"')
    b = render(W, H, 74, 52, 24, ss=4, incl=76, roll=24, rout=8, gain=1.0 if light else .95)
    c = b[..., :3] * (1 if light else .9)
    if not light:
        c = c + gaussian_filter(c, (2, 2, 0)) * .3 + gaussian_filter(c, (7, 7, 0)) * .25
    a = np.maximum(b[..., 3], c.max(-1))
    if light:  # the faint outer disk as a tint, not as a dark shade
        y, x = np.mgrid[0:H, 0:W]
        shadow = np.clip(24.5 - np.hypot(x + .5 - 74, y + .5 - 52), 0, 1)
        a = np.maximum(np.clip(c.max(-1) * 1.15, 0, 1), shadow)
    edge = np.clip(np.minimum(np.arange(W), np.arange(W)[::-1]) / 8, 0, 1) * np.clip(np.minimum(np.arange(H), np.arange(H)[::-1]) / 6, 0, 1)[:, None]
    c, a = (np.minimum(c, a[..., None]) * edge[..., None]), (np.clip(a, 0, 1) * edge)[..., None]
    o = chrome(digits(136, 21, 62, sw=10))
    c, a = c * (1 - o[..., 3:]) + o[..., :3], a * (1 - o[..., 3:]) + o[..., 3:]
    rgb = np.where(a > 1e-3, c / np.maximum(a, 1e-3), 0)
    Image.fromarray((np.concatenate([rgb, a], -1).clip(0, 1) * 255).round().astype(np.uint8), 'RGBA').save(os.path.join(ASSETS, LOGOS[name]), optimize=True)

def run(name):
    if name in LOGOS:
        web_logo(name)
        return name
    if name in ICONS:
        icon(name)
        return name
    make([name])
    light, svg = S[name]
    o = chrome(svg)
    light = np.clip(light, 0, None); light = np.where(light > .7, .7 + .3 * np.tanh((light - .7) / .3), light)
    Image.fromarray(dither565(light * (1 - o[..., 3:]) + o[..., :3])).save(os.path.join(HERE, 'Raw Images', name + '.png'), optimize=True)
    return name

if __name__ == '__main__':
    from multiprocessing import Pool
    os.makedirs(os.path.join(HERE, 'Raw Images'), exist_ok=True)
    names = sys.argv[1:] or ['initscreen2', 'miningscreen2', 'portalscreen', 'btcscreen', 'settingsscreen', 'splashscreen2', 'globalStats', *ICONS, *LOGOS]
    with Pool(4) as p:
        for n in p.imap(run, names): print(n)
