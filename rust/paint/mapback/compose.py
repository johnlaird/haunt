import math, random, json, sys
R = random.Random(11)
W, H = 1200, 540
ghost = len(sys.argv) > 1 and sys.argv[1] == 'ghost'
P = []
def add(s): P.append(s)
def poly(pts, fill, extra=''):
    add('<polygon points="%s" fill="%s" %s/>' % (' '.join('%.1f,%.1f' % p for p in pts), fill, extra))
def rect(x, y, w, h, fill, extra=''):
    add('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" fill="%s" %s/>' % (x, y, w, h, fill, extra))
defs = '''<defs>
<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">
 <stop offset="0" stop-color="#0d1622"/><stop offset=".45" stop-color="#25404a"/><stop offset=".75" stop-color="#2d4a50"/><stop offset="1" stop-color="#14222a"/></linearGradient>
<radialGradient id="halo"><stop offset="0" stop-color="#e8f4ee" stop-opacity=".9"/><stop offset=".25" stop-color="#bcd8d2" stop-opacity=".45"/><stop offset="1" stop-color="#5d8a88" stop-opacity="0"/></radialGradient>
<radialGradient id="lit"><stop offset="0" stop-color="#ffd27a"/><stop offset=".6" stop-color="#e8902e"/><stop offset="1" stop-color="#7a3a14"/></radialGradient>
<radialGradient id="gh"><stop offset="0" stop-color="#f2fbff" stop-opacity=".95"/><stop offset=".6" stop-color="#c8e4f0" stop-opacity=".6"/><stop offset="1" stop-color="#9cc4d8" stop-opacity="0"/></radialGradient>
<linearGradient id="ground" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1c2a2c"/><stop offset="1" stop-color="#090e10"/></linearGradient>
</defs>'''
rect(0, 0, W, H, 'url(#sky)')
# swirling clouds
for i in range(26):
    cx, cy = R.uniform(-50, W + 50), R.uniform(10, 230)
    rx, ry = R.uniform(90, 260), R.uniform(14, 40)
    c = R.choice(['#3c5c62', '#1a2a33', '#4a6a6c', '#22343c'])
    add('<ellipse cx="%.0f" cy="%.0f" rx="%.0f" ry="%.0f" fill="%s" opacity="%.2f" transform="rotate(%.1f %.0f %.0f)"/>' % (cx, cy, rx, ry, c, R.uniform(.35, .7), R.uniform(-12, 12), cx, cy))
# moon
add('<circle cx="330" cy="120" r="150" fill="url(#halo)"/>')
add('<circle cx="330" cy="120" r="46" fill="#e9f3ea"/>')
add('<ellipse cx="300" cy="140" rx="140" ry="16" fill="#2a4048" opacity=".75"/>')
# far hills and woods
pts = [(0, 380)] + [(x, 360 - 25 * math.sin(x / 140) - R.uniform(0, 18)) for x in range(0, W + 30, 30)] + [(W, 380)]
poly(pts + [(W, H), (0, H)], '#15232a')
for x in range(0, W, 14):
    h = R.uniform(20, 60); y = 362 - 25 * math.sin(x / 140)
    poly([(x - 8, y + 10), (x, y - h), (x + 8, y + 10)], '#101b20')
# ground
poly([(0, 420), (300, 405), (700, 415), (W, 400), (W, H), (0, H)], 'url(#ground)')

# ---- the house: centre x 770, ground 430 (shifted right by DX) ----------
add('<g transform="translate(260,65) scale(0.85)">')
B = '#1a1d24'; B2 = '#14161c'; ROOF = '#0e1015'; TRIM = '#2b2f38'
def win(x, y, w, h, lit=True, arch=True):
    f = 'url(#lit)' if lit else '#20262c'
    if arch:
        add('<path d="M%.1f %.1f L%.1f %.1f Q%.1f %.1f %.1f %.1f Q%.1f %.1f %.1f %.1f L%.1f %.1f Z" fill="%s" stroke="#090a0d" stroke-width="2.5"/>' %
            (x, y + h, x, y + h * 0.35, x, y, x + w / 2, y - h * 0.12, x + w, y, x + w, y + h * 0.35, x + w, y + h, f))
    else:
        rect(x, y, w, h, f, 'stroke="#090a0d" stroke-width="2.5"')
    add('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="#0a0b0e" stroke-width="2"/>' % (x + w / 2, y, x + w / 2, y + h))
    add('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="#0a0b0e" stroke-width="2"/>' % (x, y + h * 0.55, x + w, y + h * 0.55))
LIGHTS = []
def litwin(x, y, w, h, **k):
    win(x, y, w, h, **k)
    if k.get('lit', True):
        LIGHTS.append({"x": x + w / 2, "y": y + h / 2, "r": max(w, h) * 0.55, "col": [1.0, 0.72, 0.36], "glow": 0.5})
# main block
rect(660, 250, 250, 182, B)
poly([(650, 252), (785, 130), (920, 252)], ROOF)            # big central gable
poly([(690, 245), (785, 158), (880, 245)], B2)
# right wing, lower, with its own steep gable leaning a little
rect(900, 300, 120, 132, B2)
poly([(892, 304), (965, 205), (1030, 304)], ROOF)
# porch
rect(700, 380, 170, 8, TRIM); poly([(690, 382), (785, 350), (880, 382)], ROOF)
for x in (708, 750, 820, 862):
    rect(x, 388, 6, 44, TRIM)
# door
add('<path d="M768 432 L768 398 Q785 382 802 398 L802 432 Z" fill="url(#lit)" stroke="#090a0d" stroke-width="3"/>')
LIGHTS.append({"x": 785, "y": 410, "r": 30, "col": [1.0, 0.7, 0.34], "glow": 0.55, "reflect": [436, 520], "rw": 8})
# steps
for i in range(4):
    rect(760 - i * 6, 432 + i * 6, 50 + i * 12, 6, '#22262c')
# windows: ground floor
litwin(680, 395, 22, 30); litwin(890 - 10, 395, 22, 30, lit=False)
litwin(930, 360, 24, 34); litwin(975, 360, 24, 34, lit=False)
# first floor
litwin(690, 300, 26, 40); litwin(845, 300, 26, 40)
litwin(772, 272, 26, 44, lit=False)    # gable window, dark
# attic round window in the gable
add('<circle cx="785" cy="200" r="13" fill="url(#lit)" stroke="#090a0d" stroke-width="3"/>')
LIGHTS.append({"x": 785, "y": 200, "r": 16, "col": [1.0, 0.76, 0.4], "glow": 0.45})
# wing gable window
# --- crooked tower on the left -----------------------------------------
rect(600, 190, 70, 242, B)
poly([(592, 196), (676, 196), (668, 182), (600, 182)], TRIM)
# witch-hat spire, bent
add('<path d="M588 186 L680 186 Q660 140 650 100 Q640 60 668 28 Q628 58 618 100 Q606 150 588 186 Z" fill="%s"/>' % ROOF)
add('<line x1="668" y1="28" x2="676" y2="14" stroke="#0e1015" stroke-width="3"/>')
# tower windows: lower one lit, upper one is the ghost's
litwin(622, 330, 24, 40)
win(620, 214, 28, 46, lit=False)
GX, GY, GW, GH = 951, 246, 26, 40
if ghost:
    win(GX, GY, GW, GH, lit=False)
    # a pale figure: head, shoulders and a trailing robe, behind the glass
    add('<ellipse cx="%.1f" cy="%.1f" rx="16" ry="26" fill="url(#gh)" opacity=".75"/>' % (GX + GW / 2, GY + GH * 0.55))
    add('<circle cx="%.1f" cy="%.1f" r="6.5" fill="#eef8ff" opacity=".9"/>' % (GX + GW / 2, GY + GH * 0.32))
    add('<path d="M%.1f %.1f Q%.1f %.1f %.1f %.1f L%.1f %.1f Q%.1f %.1f %.1f %.1f Z" fill="#dbeef8" opacity=".7"/>' %
        (GX + 5, GY + GH, GX + 6, GY + GH * 0.45, GX + GW / 2, GY + GH * 0.4, GX + GW - 4, GY + GH, GX + GW / 2, GY + GH * 0.9, GX + 5, GY + GH))
    add('<circle cx="%.1f" cy="%.1f" r="1.3" fill="#0b1a24"/><circle cx="%.1f" cy="%.1f" r="1.3" fill="#0b1a24"/>' % (GX + GW / 2 - 2.5, GY + GH * 0.31, GX + GW / 2 + 2.5, GY + GH * 0.31))
    # mullions over the figure
    add('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="#0a0b0e" stroke-width="2"/>' % (GX + GW / 2, GY, GX + GW / 2, GY + GH))
    add('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="#0a0b0e" stroke-width="2"/>' % (GX, GY + GH * 0.55, GX + GW, GY + GH * 0.55))
else:
    win(GX, GY, GW, GH, lit=False)
# chimneys
rect(855, 150, 20, 70, B2); rect(851, 146, 28, 8, TRIM)
rect(990, 200, 14, 50, B2)
# roof spikes / finials
for (x, y) in ((785, 130), (965, 205)):
    add('<line x1="%d" y1="%d" x2="%d" y2="%d" stroke="#0e1015" stroke-width="3"/>' % (x, y, x, y - 18))
add('</g>')
for L in LIGHTS:
    L['x'] = L['x'] * 0.85 + 260; L['y'] = L['y'] * 0.85 + 65; L['r'] *= 0.85
    if 'reflect' in L: L['reflect'] = [v * 0.85 + 65 for v in L['reflect']]
# --- dead tree, left foreground ----------------------------------------
def branch(x, y, a, l, w, d):
    x2, y2 = x + math.cos(a) * l, y - math.sin(a) * l
    add('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="#07090b" stroke-width="%.1f" stroke-linecap="round"/>' % (x, y, x2, y2, w))
    if d > 0:
        for _ in range(R.choice([2, 2, 3])):
            branch(x2, y2, a + R.uniform(-0.8, 0.8), l * R.uniform(0.55, 0.78), w * 0.62, d - 1)
add('<path d="M95 540 Q110 430 100 330 L130 330 Q128 440 150 540 Z" fill="#07090b"/>')
for a in (1.2, 1.7, 2.3, 0.7):
    branch(115, 335, a + R.uniform(-.1, .1), R.uniform(90, 130), 14, 5)
# --- graveyard, right foreground ---------------------------------------
for i, x in enumerate(range(380, 600, 46)):
    y = 470 + R.uniform(-6, 10)
    if i % 2:
        rect(x - 4, y - 46, 8, 60, '#0a0d10'); rect(x - 18, y - 32, 36, 8, '#0a0d10')
    else:
        add('<path d="M%d %d L%d %d Q%d %d %d %d L%d %d Z" fill="#0d1114"/>' % (x - 14, y + 14, x - 14, y - 26, x, y - 44, x + 14, y - 26, x + 14, y + 14))
# iron fence
for x in range(0, W, 16):
    if 940 < x < 1000: continue
    add('<line x1="%d" y1="500" x2="%d" y2="455" stroke="#06080a" stroke-width="3"/>' % (x, x))
    poly([(x - 4, 457), (x, 446), (x + 4, 457)], '#06080a')
add('<line x1="0" y1="466" x2="940" y2="466" stroke="#06080a" stroke-width="3"/><line x1="1000" y1="466" x2="1200" y2="466" stroke="#06080a" stroke-width="3"/>')
# path to the door
poly([(950, 450), (990, 450), (1060, 540), (860, 540)], '#1c2326')
# bats
for (x, y) in ((470, 90), (520, 120), (1080, 70)):
    add('<path d="M%d %d q6 -6 12 0 q4 -4 6 2 q2 -6 6 -2 q6 -6 12 0 q-8 0 -12 6 q-6 -4 -12 0 q-4 -6 -12 -6z" fill="#05070a"/>' % (x, y))
svg = '<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" viewBox="0 0 %d %d">%s%s</svg>' % (W, H, W, H, defs, ''.join(P))
name = 'MapBackGhost' if ghost else 'MapBack'
open('ref/%s.svg' % name, 'w').write(svg)
LIGHTS.insert(0, {"x": 330, "y": 120, "r": 60, "col": [0.85, 0.95, 0.9], "glow": 0.5})
if ghost:
    LIGHTS.append({"x": (GX + GW / 2) * 0.85 + 260, "y": (GY + GH / 2) * 0.85 + 65, "r": 17, "col": [0.78, 0.9, 1.0], "glow": 0.35})
cfg = {"seed": 21, "gamma": 0.85, "gain": 1.08, "horizontal": [[0, 240]], "lights": LIGHTS,
       "mist": [[400, 445, 0.13, [0.5, 0.6, 0.64]], [470, 520, 0.1, [0.42, 0.5, 0.55]]]}
try:
    scenes = json.load(open('scenes.json'))
except Exception:
    scenes = {}
scenes[name] = cfg
json.dump(scenes, open('scenes.json', 'w'), indent=1)
print('ghost window', GX * 0.85 + 260, GY * 0.85 + 65, GW * 0.85, GH * 0.85)
