"""Szkielet Aksela: pozy i animacje (wspólne dla SVG i Blendera) oraz rysowanie SVG."""
import math, re, pathlib

ROOT = pathlib.Path(__file__).resolve().parents[3]
FPS = 20
INK = '#2e2468'; BODY = '#ff9fd6'; BELLY = '#ffd3ea'; LIMB = '#f884cb'; TAIL = '#f257cf'
SHOULDER_L, SHOULDER_R = (158, 278), (242, 278)
REST_L, REST_R = (124, 318), (276, 318)

# Skrzela wprost z oryginalnego rysunku: 6 kryształów po 6 wielokątów.
_polys = re.findall(r'<polygon [^>]+/>', (ROOT / 'docs/maskotka/aksel.svg').read_text())
GILLS = [''.join(_polys[i * 6:i * 6 + 6]) for i in range(6)]
GILL_BASE = [(104, 128), (90, 165), (94, 208), (296, 128), (310, 165), (306, 208)]

def ease(t): t = max(0.0, min(1.0, t)); return t * t * (3 - 2 * t)

def kf(t, keys):
    """Płynne przejście między klatkami kluczowymi [(czas, wartość lub krotka)]."""
    if t <= keys[0][0]: return keys[0][1]
    for (a, va), (b, vb) in zip(keys, keys[1:]):
        if t <= b:
            u = ease((t - a) / (b - a))
            if isinstance(va, tuple): return tuple(x + (y - x) * u for x, y in zip(va, vb))
            return va + (vb - va) * u
    return keys[-1][1]

def wave(t, n=1, ph=0.0): return math.sin(2 * math.pi * (t * n + ph))

def base(t):
    """Oddech, lekkie falowanie skrzeli i ogona, mrugnięcie."""
    return dict(dy=0.0, sq=1 + 0.018 * wave(t, 2), head=1.2 * wave(t, 1), hx=0.0, hy=2.5 * wave(t, 2, .12),
                hl=REST_L, hr=REST_R, eyes='blink' if .86 < t < .91 else 'open', mouth='smile', look=(0.0, 0.0),
                gill=4 * wave(t, 2, -.15), tail=5 * wave(t, 1, .2), feet=(0.0, 0.0), back=[], front=[])

# ---------------------------------------------------------------- animacje
def a_idle(t):
    p = base(t); p['look'] = kf(t, [(0, (0, 0)), (.3, (0, 0)), (.38, (7, -2)), (.62, (7, -2)), (.7, (0, 0))]); return p

def a_sleep(t):
    p = base(t); s = wave(t, 1)
    p.update(eyes='closed', mouth='o' if s > .5 else 'flat', head=9 + 2 * s, hy=10 + 7 * s, sq=1 + .045 * s,
             hl=(150, 338), hr=(250, 338), gill=-10 + 3 * s, tail=2 * s)
    for i in range(3):
        u = (t + i / 3) % 1
        p['front'].append(('z', 300 + 46 * u + 8 * wave(u, 2), 120 - 90 * u, 14 + 26 * u, ease(1 - u)))
    return p

def a_wave(t):
    p = base(t)
    up = (318, 188)
    swing = 20 * wave(t * 1.0, 5) if .2 < t < .8 else 0
    hr = kf(t, [(0, REST_R), (.06, (262, 330)), (.18, up), (.82, up), (.95, REST_R)])
    p.update(hr=(hr[0] + swing, hr[1] + abs(swing) * .35), head=kf(t, [(0, 0), (.2, -7), (.8, -7), (1, 0)]),
             eyes='happy' if .25 < t < .75 else p['eyes'], mouth='big' if .25 < t < .75 else 'smile',
             dy=kf(t, [(0, 0), (.08, 5), (.2, -9), (.3, 0)]), gill=9 * wave(t, 5, -.1) if .2 < t < .8 else p['gill'])
    return p

def a_listen(t):
    p = base(t); side = wave(t, 1)
    p.update(head=9 * side, hr=(292 if side > 0 else 276, 190 if side > 0 else 318), look=(9 * side, -3),
             mouth='flat', gill=13 * wave(t, 6))
    for i in range(3):
        u = (t * 2 + i / 3) % 1
        p['back'].append(('ring', 200, 160, 120 + 90 * u, 1 - u))
    return p

def a_sad(t):
    p = base(t)
    join = kf(t, [(0, 0), (.25, 0), (.45, 1), (.55, 1), (.7, 0), (1, 0)])
    p.update(hl=(106 + 72 * join, 296), hr=(294 - 72 * join, 296), eyes='sad', mouth='o' if .42 < join else 'sad',
             head=kf(t, [(0, 0), (.45, 0), (.7, -6), (1, 0)]), hy=p['hy'] + kf(t, [(0, 0), (.6, 0), (.75, 12), (1, 0)]),
             gill=-16, tail=-8 + 2 * wave(t))
    p['front'] += [('plug', p['hl'][0], p['hl'][1], 1), ('plug', p['hr'][0], p['hr'][1], -1)]
    return p

def a_badge(t):
    p = base(t)
    up = kf(t, [(0, 0), (.1, -.1), (.28, 1.08), (.36, 1), (1, 1)])
    p.update(hl=(REST_L[0] + 16 * up, REST_L[1] - 40 * up), hr=(REST_R[0] - 16 * up, REST_R[1] - 40 * up),
             eyes='happy' if .3 < t < .6 else p['eyes'], mouth='big' if t > .28 else 'smile')
    p['front'].append(('badge', 200, 352 - 54 * up, up))
    return p

def a_cover(t):
    p = base(t)
    u = kf(t, [(0, 0), (.08, -.08), (.3, 1.06), (.4, 1), (1, 1)])
    p.update(hl=(REST_L[0] + 26 * u, REST_L[1] - 142 * u), hr=(REST_R[0] - 26 * u, REST_R[1] - 142 * u),
             eyes='closed' if u > .5 else 'open', mouth='smile', dy=kf(t, [(0, 0), (.3, -6), (.45, 0)]), head=3 * wave(t, 1),
             bighands=max(0.0, min(1.0, (u - .4) * 2.5)))
    return p

def a_peek(t):
    p = a_cover(1.0 if t > 1 else .7)
    q = base(t)
    out = kf(t, [(0, 0), (.25, 1), (.8, 1), (1, 0)])
    q.update(hl=(150, 176), hr=(250 + 40 * out, 176 + 46 * out), bighands=1.0, eyes='peek' if out > .4 else 'closed',
             mouth='o' if out > .4 else 'smile', look=(-6 * out, 0), head=-6 * out)
    return q

def a_weak(t):
    p = base(t)
    droop = kf(t, [(0, 0), (.3, 0), (.55, 1), (1, 1)])
    p.update(hr=(292, 262 + 34 * droop), mouth='flat' if droop < .5 else 'sad', eyes='half' if droop > .5 else p['eyes'],
             head=6 * droop)
    p['front'].append(('lock', p['hr'][0] + 14, p['hr'][1] - 22, False, 14 * droop * wave(t, 5)))
    return p

def a_strong(t):
    p = base(t)
    u = kf(t, [(0, 0), (.12, -.12), (.3, 1.1), (.42, 1), (1, 1)])
    p.update(hr=(276 + 34 * u, 318 - 130 * u), eyes='happy', mouth='big', dy=kf(t, [(0, 0), (.12, 8), (.3, -20), (.45, 0)]))
    p['front'].append(('lock', p['hr'][0] + 8, p['hr'][1] - 26, True, 0))
    for i in range(5):
        u2 = (t * 1.5 + i / 5) % 1
        p['front'].append(('spark', 318 + 46 * math.cos(i * 1.7), 160 + 46 * math.sin(i * 1.7), 6 + 9 * (1 - u2), 1 - u2))
    return p

def a_measure(t):
    p = base(t)
    ext = kf(t, [(0, .06), (.14, .06), (.52, 1), (.66, 1), (.78, .06), (1, .06)])
    lx = 168 - 120 * ext
    p.update(hl=(lx + 6, 316), hr=(232 + 120 * ext, 316), look=(9 * wave(t, 1), 6), mouth='flat' if ext > .5 else 'smile',
             head=5 * wave(t, 1))
    p['front'] += [('tape', p['hl'][0], p['hr'][0], 316), ('hat', 200 + p['hx'], 78 + p['hy'], p['head'])]
    return p

def a_serious(t):
    p = base(t)
    up = kf(t, [(0, 0), (.22, 1.12), (.3, 1), (1, 1)])
    p.update(eyes='wide', mouth='flat', head=kf(t, [(0, 0), (.45, 0), (.55, -5), (.68, 5), (.8, 0)]), sq=1.0, gill=-6,
             hl=(128, 322 - 22 * up), hr=(272, 322 - 22 * up), blink=False)
    p['front'].append(('sign', 200, 372 - 62 * up))
    return p

def a_lock(t):
    p = base(t)
    turn = kf(t, [(0, 0), (.3, 0), (.42, 40), (.5, 0), (.62, 40), (.72, 0), (1, 0)])
    lid = kf(t, [(0, 34), (.2, 0), (1, 0)])
    p.update(hl=(158, 320), hr=kf(t, [(0, (262, 300)), (.26, (312, 336)), (.75, (312, 336)), (1, (262, 300))]),
             look=(8, 7), eyes='happy' if t > .74 else p['eyes'])
    p['front'].append(('chest', 318, 356, lid, turn))
    return p

def a_think(t):
    p = base(t)
    p.update(hr=(228 + 3 * wave(t, 4), 256), look=(8, -8), mouth='flat', head=8, eyes=p['eyes'])
    for i, (x, y, s) in enumerate([(300, 112, 10), (322, 88, 15), (352, 52, 34)]):
        if t > .08 + .12 * i: p['front'].append(('bubble', x, y + 4 * wave(t, 2, i / 3), s, '?' if i == 2 else ''))
    return p

def a_recolor(t):
    """0–0.45 zmiana kolorów i zdziwienie, potem puk w głowę i powrót."""
    p = base(t)
    if t < .48:
        look = 14 * wave(t, 6)
        p.update(eyes='wide', mouth='o', look=(look, 0), hl=(104, 236), hr=(296, 236), dy=-12 * abs(wave(t, 4)), gill=16 * wave(t, 7))
    elif t < .8:
        u = (t - .48) / .32
        knock = max(0.0, wave(u * 3, 1, -.25))
        p.update(hr=(304 - 34 * knock, 112 + 8 * knock), eyes='closed', mouth='flat', head=-8 + 6 * knock, hx=-5 * knock, look=(0, 0))
        if knock > .85: p['front'].append(('puk', 340, 66))
    else:
        p.update(eyes='happy', mouth='big', dy=kf(t, [(.8, 0), (.87, -20), (.95, 0)]), hl=(108, 260), hr=(292, 260))
    return p

def a_tower(t):
    p = base(t)
    n = 6
    step = min(n - 1, int(t * n)); u = t * n - step
    placed = step + (1 if u > .72 else 0)
    target = (330, 350 - 38 * step)
    if u < .3: hr = kf(u, [(0, (276, 318)), (.3, (262, 334))])
    elif u < .72: hr = kf(u, [(.3, (262, 334)), (.52, (322, target[1] - 70)), (.72, (target[0] - 14, target[1]))])
    else: hr = kf(u, [(.72, (target[0] - 14, target[1])), (1, (276, 318))])
    for i in range(min(placed, n)): p['back'].append(('block', 342 + 5 * (i % 2), 350 - 38 * i, i))
    if .3 <= u <= .72: p['front'].append(('block', hr[0] + 12, hr[1] - 6, step))
    p.update(hr=hr, look=(9, 6 - 2.5 * step), head=kf(u, [(0, 0), (.3, 7), (.6, -2), (1, 0)]),
             eyes='happy' if t > .9 else p['eyes'], shift=-44)
    return p

def a_error(t):
    p = base(t)
    p.update(mouth='sad', eyes='sad', head=-7 + 3 * wave(t, 2), hr=(298, 274 + 5 * wave(t, 2)), gill=-18, tail=-6,
             hl=(190, 300) if .5 < t < .75 else REST_L)
    p['front'] += [('plaster', 252 + p['hx'], 100 + p['hy']), ('note', p['hr'][0] + 18, p['hr'][1])]
    return p

def a_party(t):
    p = base(t)
    jump = -52 * abs(wave(t, 2))
    land = 1 - abs(wave(t, 2))
    p.update(dy=jump, sq=1 - .1 * max(0, land - .7) * 3, eyes='happy', mouth='big', hl=(92, 196 + 30 * abs(wave(t, 4))),
             hr=(308, 196 + 30 * abs(wave(t, 4, .25))), gill=18 * wave(t, 4), tail=16 * wave(t, 4, .3), feet=(-6 * land, 6 * land))
    for i in range(30):
        u = (t * 2 + i * .137) % 1
        p['front'].append(('confetti', (i * 67 + 13) % 400, 420 * u - 20, i, u * 900 + i * 30))
    return p

def a_chess(t):
    p = base(t)
    reach = kf(t, [(0, 0), (.45, 0), (.6, 1), (.72, 1), (.86, 0)])
    p.update(hr=(276 + 38 * reach, 318 - 4 * reach - 30 * math.sin(math.pi * min(1, max(0, (t - .6) / .26)))),
             hl=kf(t, [(0, (228, 262)), (.4, (232, 258)), (.5, (128, 318)), (.9, (228, 262))]),
             look=(10, 8), mouth='flat' if t < .6 else 'smile', head=8 - 4 * reach, shift=-52)
    p['front'].append(('board', 326, 348, 0 if t < .6 else min(1, (t - .6) / .12)))
    return p

def a_wait(t):
    """Siedzi i cierpliwie czeka: stuka łapką, ziewa, patrzy za bąbelkiem."""
    p = base(t)
    yawn = kf(t, [(0, 0), (.55, 0), (.65, 1), (.75, 1), (.83, 0)])
    bx, by = 60 + 300 * t, 150 + 40 * wave(t, 2)
    p.update(hl=(186, 316), hr=(214, 316 - 10 * max(0, wave(t, 10)) * (t < .5)), look=((bx - 200) / 22, (by - 190) / 14),
             feet=(0, -8 * max(0, wave(t, 8)) * (t < .5)), dy=10, sq=.97)
    if yawn > .2:
        p.update(mouth='yawn', eyes='closed', hr=(214 + 24 * yawn, 316 - 80 * yawn), head=-6 * yawn)
    p['front'].append(('soap', bx, by, 14 + 2 * wave(t, 5)))
    return p

def walk(t):
    """Idzie do serwera, bierze plik, niesie do komputera i wkłada do obudowy (widok z boku)."""
    s = dict(x=200.0, face=1, phase=0.0, carry=False, lean=0.0, reach=0.0, happy=False, slot=0.0)
    if t < .28:   u = t / .28; s.update(x=268 - 140 * ease(u), face=-1, phase=u * 3)
    elif t < .38: u = (t - .28) / .1; s.update(x=128, face=-1, reach=math.sin(math.pi * u), lean=8 * math.sin(math.pi * u), carry=u > .5)
    elif t < .44: s.update(x=128, face=1, carry=True)
    elif t < .72: u = (t - .44) / .28; s.update(x=128 + 142 * ease(u), carry=True, phase=u * 3, lean=5)
    elif t < .84: u = (t - .72) / .12; s.update(x=270, reach=math.sin(math.pi * u), lean=10 * math.sin(math.pi * u), carry=u < .5, slot=ease((u - .35) * 2))
    else:         u = (t - .84) / .16; s.update(x=270, happy=u < .7, face=1 if u < .7 else -1, slot=1.0)
    s['bob'] = -6 * abs(math.sin(math.pi * s['phase'] * 2)) if s['phase'] else 0.0
    return s

# nazwa: (funkcja, długość w sekundach)
ANIMS = dict(idle=(a_idle, 4), sleep=(a_sleep, 3.6), wave=(a_wave, 2.8), listen=(a_listen, 3), sad=(a_sad, 3.6),
             badge=(a_badge, 3), cover=(a_cover, 2.6), peek=(a_peek, 2.6), weak=(a_weak, 2.6), strong=(a_strong, 2.4),
             measure=(a_measure, 3.6), serious=(a_serious, 3), lock=(a_lock, 3), think=(a_think, 3), recolor=(a_recolor, 4),
             tower=(a_tower, 6), error=(a_error, 3), party=(a_party, 2.4), chess=(a_chess, 3.4), wait=(a_wait, 6),
             fetch=(None, 7))
# animacje grane raz i zatrzymane na końcu
ONCE = {'badge': .4, 'cover': .45, 'strong': .45, 'serious': .35}

def frames(name, fps=None):
    fn, secs = ANIMS[name]
    n = int(secs * (fps or (16 if name != 'fetch' else 18)))
    return [(i / n) for i in range(n)], n / secs

# ---------------------------------------------------------------- rysowanie SVG
def ell(cx, cy, rx, ry, fill, rot=0, extra=''):
    return f'<ellipse cx="{cx:.1f}" cy="{cy:.1f}" rx="{rx:.1f}" ry="{ry:.1f}" fill="{fill}" transform="rotate({rot:.1f} {cx:.1f} {cy:.1f})" {extra}/>'

DEFS = '''<defs>
<linearGradient id="metal" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#9aa0b8"/></linearGradient>
<radialGradient id="hat" cx=".35" cy=".25" r=".9"><stop offset="0" stop-color="#fff3a8"/><stop offset=".45" stop-color="#ffc21c"/><stop offset="1" stop-color="#c77b00"/></radialGradient>
<linearGradient id="wood" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#a5672f"/><stop offset="1" stop-color="#5c3414"/></linearGradient>
</defs>'''

def prop(k, a):
    o = f'stroke="{INK}" stroke-width="3.5" stroke-linejoin="round" stroke-linecap="round"'
    if k == 'z':
        x, y, s, op = a
        return f'<path d="M{x} {y}h{s*.7}l{-s*.7} {s*.8}h{s*.7}" fill="none" stroke="#b9a6ff" stroke-width="{2+s/9}" stroke-linecap="round" stroke-linejoin="round" opacity="{op:.2f}"/>'
    if k == 'ring':
        x, y, r, op = a
        return f'<path d="M{x-r*.8} {y-r*.6} A{r} {r} 0 0 1 {x+r*.8} {y-r*.6}" fill="none" stroke="#8fd8ff" stroke-width="7" stroke-linecap="round" opacity="{op*.8:.2f}"/>'
    if k == 'plug':
        x, y, d = a
        cable = f'<path d="M{x-d*16} {y+4} C{x-d*60} {y+10} {x-d*40} {y+90} {x-d*130} {y+66}" fill="none" stroke="#4a5070" stroke-width="11" stroke-linecap="round"/>'
        g = f'<g transform="translate({x} {y}) scale({d} 1)"><rect x="-18" y="-13" width="26" height="26" rx="5" fill="#6d7599" {o}/><rect x="8" y="-10" width="20" height="20" rx="2" fill="url(#metal)" {o}/><path d="M13 -5v10M19 -5v10M25 -5v10" stroke="#d99a00" stroke-width="2.5"/></g>'
        return cable + g
    if k == 'badge':
        x, y, up = a
        return (f'<g transform="translate({x} {y}) rotate({(1-up)*-12})"><path d="M-26 -30 L0 -52 L26 -30" fill="none" stroke="#8e3fc4" stroke-width="6"/>'
                f'<rect x="-66" y="-34" width="132" height="78" rx="10" fill="#fff" {o}/><rect x="-66" y="-34" width="132" height="18" rx="9" fill="#8e3fc4"/>'
                f'<circle cx="-40" cy="10" r="17" fill="{BODY}" {o}/><circle cx="-45" cy="8" r="2.5" fill="{INK}"/><circle cx="-35" cy="8" r="2.5" fill="{INK}"/><path d="M-45 15q5 5 10 0" fill="none" stroke="{INK}" stroke-width="2"/>'
                f'<path d="M-12 1h64M-12 15h48M-12 29h56" stroke="#b9b3d6" stroke-width="7" stroke-linecap="round"/></g>')
    if k == 'lock':
        x, y, strong, rot = a
        sh = f'<path d="M-15 0V-14a15 15 0 0 1 30 0V0" fill="none" stroke="url(#metal)" stroke-width="9"/>'
        if strong:
            body = (f'<path d="M-28 -2H28L38 16L0 56L-38 16Z" fill="#f257cf" {o}/><path d="M-28 -2L-12 16H-38Z" fill="#ffbfe2"/>'
                    f'<path d="M-12 16L0 -2L12 16Z" fill="#ff8fd0"/><path d="M12 16L28 -2L38 16Z" fill="#d446c6"/><path d="M-38 16H-12L0 56Z" fill="#8e3fc4"/><path d="M38 16H12L0 56Z" fill="#4e319c"/>')
        else:
            body = f'<rect x="-27" y="-2" width="54" height="46" rx="5" fill="#d9c8a0" {o}/><path d="M-20 6l14 10-8 8 16 14M8 2l-4 12 16 6" fill="none" stroke="#9c8a60" stroke-width="2.5"/><circle cy="18" r="6" fill="{INK}"/>'
        return f'<g transform="translate({x} {y}) rotate({rot})">{sh}{body}</g>'
    if k == 'tape':
        x1, x2, y = a
        ticks = ''.join(f'<path d="M{x} {y-9}v{10 if i%5==0 else 5}" stroke="{INK}" stroke-width="2"/>' for i, x in enumerate(range(int(x1) + 8, int(x2) - 30, 8)))
        return (f'<rect x="{x1}" y="{y-9}" width="{max(8,x2-x1-20)}" height="18" fill="#ffe14a" {o}/>{ticks}'
                f'<path d="M{x1} {y-13}v26h-7" fill="none" stroke="url(#metal)" stroke-width="7"/>'
                f'<g transform="translate({x2} {y})"><rect x="-28" y="-28" width="56" height="56" rx="14" fill="url(#hat)" {o}/><circle r="17" fill="#3a3560" {o}/><circle r="7" fill="url(#metal)"/><rect x="-10" y="-35" width="20" height="10" rx="4" fill="#c4223a" {o}/></g>')
    if k == 'hat':
        x, y, rot = a
        return (f'<g transform="translate({x} {y}) rotate({rot})"><path d="M-78 22C-78 -34 -40 -56 0 -56S78 -34 78 22Z" fill="url(#hat)" {o}/>'
                f'<path d="M-14 -55V14H14V-55" fill="#ffd23f" {o}/><rect x="-100" y="16" width="200" height="18" rx="9" fill="url(#hat)" {o}/>'
                f'<path d="M-58 -16q10 -22 30 -30" fill="none" stroke="#fff" stroke-width="7" opacity=".7" stroke-linecap="round"/></g>')
    if k == 'sign':
        x, y = a
        return (f'<g transform="translate({x} {y})"><rect x="-106" y="-40" width="212" height="86" rx="12" fill="#fff" stroke="#c4223a" stroke-width="10"/>'
                f'<path d="M-72 -20L-52 16H-92Z" fill="#ffcc00" {o}/><path d="M-72 -8v11M-72 10v1" stroke="{INK}" stroke-width="5" stroke-linecap="round"/>'
                f'<text x="24" y="-2" text-anchor="middle" font-family="Adwaita Sans,sans-serif" font-weight="800" font-size="27" fill="#c4223a">SKASUJĘ</text>'
                f'<text x="24" y="28" text-anchor="middle" font-family="Adwaita Sans,sans-serif" font-weight="800" font-size="27" fill="#c4223a">DYSK!</text></g>')
    if k == 'chest':
        x, y, lid, key = a
        return (f'<g transform="translate({x} {y})"><rect x="-54" y="-42" width="108" height="56" rx="6" fill="url(#wood)" {o}/>'
                f'<g transform="rotate({-lid} 54 -42)"><path d="M-54 -42C-54 -82 54 -82 54 -42Z" fill="url(#wood)" {o}/><path d="M-30 -70V-42M30 -70V-42" stroke="url(#metal)" stroke-width="9"/></g>'
                f'<path d="M-30 -42V14M30 -42V14M-54 -42H54" stroke="url(#metal)" stroke-width="9"/><rect x="-13" y="-40" width="26" height="28" rx="5" fill="#ffd45a" {o}/>'
                f'<circle cy="-28" r="4" fill="{INK}"/><g transform="translate(-10 -28) rotate({key})"><path d="M0 0h-24M-18 0v9M-12 0v7" stroke="#ffd45a" stroke-width="6" stroke-linecap="round"/><circle cx="-32" r="9" fill="none" stroke="#ffd45a" stroke-width="6"/></g></g>')
    if k == 'bubble':
        x, y, s, t = a
        txt = f'<text x="{x}" y="{y+s*.38}" text-anchor="middle" font-family="sans-serif" font-weight="800" font-size="{s*1.2}" fill="#8e3fc4">{t}</text>' if t else ''
        return f'<circle cx="{x}" cy="{y}" r="{s}" fill="#fff" {o}/>{txt}'
    if k == 'soap':
        x, y, r = a
        return f'<circle cx="{x}" cy="{y}" r="{r}" fill="#bfeaff" opacity=".45" stroke="#8fd8ff" stroke-width="3"/><path d="M{x-r*.55} {y-r*.1}a{r*.6} {r*.6} 0 0 1 {r*.45} {-r*.45}" fill="none" stroke="#fff" stroke-width="3" stroke-linecap="round"/>'
    if k == 'block':
        x, y, i = a
        c = ['#f257cf', '#8e3fc4', '#6a5cff', '#d446c6', '#4cc9f0', '#ff8fd0'][i % 6]
        return (f'<g transform="translate({x} {y})"><path d="M-28 -10L0 -24L28 -10L0 4Z" fill="{c}" {o}/><path d="M-28 -10L0 4V30L-28 16Z" fill="{c}" {o}/>'
                f'<path d="M28 -10L0 4V30L28 16Z" fill="{c}" {o}/><path d="M-28 -10L0 4V30L-28 16Z" fill="#000" opacity=".18"/><path d="M28 -10L0 4V30L28 16Z" fill="#000" opacity=".38"/><path d="M-28 -10L0 -24L28 -10L0 4Z" fill="#fff" opacity=".3"/></g>')
    if k == 'plaster':
        x, y = a
        return (f'<g transform="translate({x} {y}) rotate(-24)"><rect x="-38" y="-14" width="76" height="28" rx="13" fill="#f3c995" {o}/><rect x="-13" y="-14" width="26" height="28" fill="#e6b57c" {o}/>'
                + ''.join(f'<circle cx="{dx}" cy="{dy}" r="2" fill="#b98a58"/>' for dx in (-27, -21, 21, 27) for dy in (-5, 5)) + '</g>')
    if k == 'note':
        x, y = a
        return (f'<g transform="translate({x} {y}) rotate(7)"><path d="M-32 -44H18L36 -26V46H-32Z" fill="#fff" {o}/><path d="M18 -44V-26H36" fill="#dcd8ef" {o}/>'
                f'<path d="M-20 -22h28M-20 -6h44M-20 10h44M-20 26h30" stroke="#9a93bd" stroke-width="5" stroke-linecap="round"/></g>')
    if k == 'puk':
        x, y = a
        return (f'<path d="M{x} {y-34}L{x+10} {y-12}L{x+36} {y-16}L{x+18} {y+4}L{x+32} {y+26}L{x+6} {y+17}L{x-10} {y+36}L{x-13} {y+10}L{x-38} {y+2}L{x-16} {y-10}L{x-20} {y-32}Z" fill="#ffd84a" {o}/>'
                f'<text x="{x}" y="{y+8}" text-anchor="middle" font-family="sans-serif" font-weight="900" font-size="21" fill="{INK}">PUK!</text>')
    if k == 'spark':
        x, y, r, op = a
        return f'<path d="M{x} {y-r}Q{x} {y} {x+r} {y}Q{x} {y} {x} {y+r}Q{x} {y} {x-r} {y}Q{x} {y} {x} {y-r}Z" fill="#fff6a8" opacity="{op:.2f}"/>'
    if k == 'confetti':
        x, y, i, r = a
        return f'<rect x="{x}" y="{y}" width="9" height="15" rx="2" fill="hsl({i*47%360} 90% 62%)" transform="rotate({r:.0f} {x+4} {y+7})"/>'
    if k == 'board':
        x, y, moved = a
        cells = ''.join(f'<path d="M{-52+c*26+(3-r)*4} {-34+r*13}h26l-4 13h-26Z" fill="{"#fff" if (r+c)%2==0 else "#6a3fc0"}"/>' for r in range(4) for c in range(4))
        def pawn(px, py, col): return f'<g transform="translate({px} {py})"><path d="M-9 8h18l-4-16h-10Z" fill="{col}" {o}/><circle cy="-13" r="8" fill="{col}" {o}/></g>'
        return (f'<g transform="translate({x} {y})"><path d="M-44 20l-6 36M56 20l6 36" stroke="#5c3414" stroke-width="10" stroke-linecap="round"/><rect x="-60" y="16" width="124" height="13" rx="5" fill="url(#wood)" {o}/>'
                f'{cells}{pawn(-24+26*moved,-20+4*moved,"#fff")}{pawn(30,0,"#2e2468")}{pawn(6,-28,"#2e2468")}</g>')
    raise ValueError(k)

def arm(shoulder, hand, big=0.0):
    (sx, sy), (hx, hy) = shoulder, hand
    side = -1 if sx < 200 else 1
    mx, my = (sx + hx) / 2 + side * 22, (sy + hy) / 2 + 10
    path = f'M{sx} {sy}Q{mx:.1f} {my:.1f} {hx:.1f} {hy:.1f}'
    toes = ''.join(ell(hx + dx, hy - 13 - 2 * big + abs(dx) * .25, 6 + 3 * big, 7 + 3 * big, LIMB) for dx in (-12, 0, 12))
    return (f'<path d="{path}" fill="none" stroke="#e873bb" stroke-width="31" stroke-linecap="round"/>'
            f'<path d="{path}" fill="none" stroke="{LIMB}" stroke-width="26" stroke-linecap="round"/>' + toes + ell(hx, hy, 18 + 13 * big, 17 + 9 * big, LIMB))

def face(p, cx, cy):
    out = ''; lx, ly = p['look']; eyes = p['eyes']
    for i, x in enumerate((146, 254)):
        y = 172; k = eyes
        if k == 'peek': k = 'closed' if i == 0 else 'wide'
        if k in ('closed', 'blink'): out += f'<path d="M{x-16} {y}q16 13 32 0" stroke="{INK}" stroke-width="7" fill="none" stroke-linecap="round"/>'
        elif k == 'happy': out += f'<path d="M{x-16} {y+7}q16 -22 32 0" stroke="{INK}" stroke-width="8" fill="none" stroke-linecap="round"/>'
        else:
            r = 21 if k == 'wide' else 17
            out += f'<circle cx="{x+lx:.1f}" cy="{y+ly:.1f}" r="{r}" fill="{INK}"/><circle cx="{x+lx+5:.1f}" cy="{y+ly-6:.1f}" r="{r*.34:.1f}" fill="#fff"/><circle cx="{x+lx-5:.1f}" cy="{y+ly+6:.1f}" r="{r*.16:.1f}" fill="#fff" opacity=".8"/>'
            if k == 'half': out += f'<path d="M{x-20} {y-22}H{x+20}V{y-2}H{x-20}Z" fill="{BODY}"/><path d="M{x-19} {y-2}h38" stroke="{INK}" stroke-width="5" stroke-linecap="round"/>'
            if k == 'sad': out += f'<path d="M{x-20 if i==0 else x-18} {y-24 if i==0 else y-36}L{x+18 if i==0 else x+20} {y-36 if i==0 else y-24}" stroke="{INK}" stroke-width="6" stroke-linecap="round"/>'
    out += ell(122, 206, 18, 11, TAIL, extra='opacity=".55"') + ell(278, 206, 18, 11, TAIL, extra='opacity=".55"')
    m = p['mouth']; line = f'fill="none" stroke="{INK}" stroke-width="6.5" stroke-linecap="round"'
    if m == 'smile': out += f'<path d="M176 197Q200 224 224 197" {line}/>'
    elif m == 'big': out += f'<path d="M172 196Q200 248 228 196Z" fill="{INK}" stroke="{INK}" stroke-width="6" stroke-linejoin="round"/><path d="M186 220q14 -12 28 0q-14 14 -28 0Z" fill="#ff7fb8"/>'
    elif m == 'flat': out += f'<path d="M184 207h32" {line}/>'
    elif m == 'sad': out += f'<path d="M180 217Q200 196 220 217" {line}/>'
    elif m == 'o': out += ell(200, 209, 10, 13, INK)
    elif m == 'yawn': out += ell(200, 217, 21, 27, INK) + ell(200, 230, 12, 9, '#ff7fb8')
    return out

def front(p):
    hx, hy = p['hx'], p['hy']
    def gills():
        out = ''
        for i, (poly, (bx, by)) in enumerate(zip(GILLS, GILL_BASE)):
            d = -1 if i < 3 else 1
            out += f'<g transform="rotate({d*p["gill"]*(1+.3*(i%3-1)):.1f} {bx} {by})">{poly}</g>'
        return out
    tail = f'<g transform="rotate({p["tail"]:.1f} 240 340)"><path d="M235 310C300 345 350 320 352 262C372 330 322 385 228 355Z" fill="{TAIL}"/></g>'
    fl, fr = p['feet']
    s = ''.join(prop(k, a) for k, *a in p['back'])
    sq = p['sq']
    s += f'<g transform="translate({p.get("shift",0)} {p["dy"]:.1f})"><g transform="translate(200 368) scale({2-sq:.3f} {sq:.3f}) translate(-200 -368)">'
    s += tail + ell(200, 300, 68, 62, BODY) + ell(200, 314, 41, 40, BELLY)
    s += ell(160, 354 + fl, 31, 17, LIMB) + ell(240, 354 + fr, 31, 17, LIMB)
    head = f'translate({hx:.1f} {hy:.1f}) rotate({p["head"]:.1f} 200 270)'
    s += f'<g transform="{head}">{gills()}{ell(200, 175, 128, 102, BODY)}{face(p, 200, 175)}</g>'
    big = p.get('bighands', 0.0)
    s += arm(SHOULDER_L, p['hl'], big) + arm(SHOULDER_R, p['hr'], big)
    s += '</g></g>'
    s += ''.join(f'<g transform="translate({p.get("shift",0)} 0)">{prop(k, a)}</g>' if k not in ('block', 'board', 'confetti', 'chest', 'z') and p.get('shift') else prop(k, a) for k, *a in p['front'])
    return s

def scenery(w):
    rack = '<g transform="translate(10 196)"><rect width="72" height="176" rx="9" fill="#2b2a48" stroke="#7a70c0" stroke-width="4"/>'
    for i in range(4):
        on = (w['t'] * 14 + i * 2) % 3 < 1.6
        rack += f'<rect x="9" y="{12+i*40}" width="54" height="30" rx="4" fill="#15142a"/><path d="M15 {20+i*40}h24M15 {28+i*40}h24M15 {36+i*40}h16" stroke="#4a4780" stroke-width="3"/><circle cx="53" cy="{27+i*40}" r="4.5" fill="{"#4ade80" if on else "#1d4d33"}"/>'
    rack += '</g>'
    done = w['slot'] >= 1
    pc = (f'<g transform="translate(312 204)"><rect width="80" height="168" rx="9" fill="#e7e4f7" stroke="#6a62a0" stroke-width="4"/>'
          f'<rect x="10" y="12" width="60" height="92" rx="5" fill="#1b1a30"/><path d="M18 26h44M18 38h44" stroke="#3f3c70" stroke-width="6"/>'
          f'<rect x="18" y="{52}" width="44" height="12" rx="3" fill="{"#4ade80" if done else "#3f3c70"}"/><circle cx="40" cy="84" r="12" fill="none" stroke="#6a62a0" stroke-width="4"/>'
          f'<path d="M40 74a10 10 0 0 1 0 20a10 10 0 0 1 0 -20M30 84h20M40 74v20" stroke="#6a62a0" stroke-width="2" fill="none" transform="rotate({w["t"]*1800 if done else 0:.0f} 40 84)"/>'
          f'<circle cx="40" cy="128" r="11" fill="{"#4ade80" if done else "#b9b4da"}" stroke="#6a62a0" stroke-width="3"/><path d="M22 150h36" stroke="#b9b4da" stroke-width="5" stroke-linecap="round"/></g>')
    tick = '<path d="M338 176l12 13 24-28" fill="none" stroke="#4ade80" stroke-width="10" stroke-linecap="round" stroke-linejoin="round"/>' if done else ''
    return rack, pc + tick

FILE = f'<path d="M-19 -25H7L20 -12V25H-19Z" fill="#fff" stroke="{INK}" stroke-width="3.5" stroke-linejoin="round"/><path d="M7 -25V-12H20" fill="#dcd8ef" stroke="{INK}" stroke-width="3"/><path d="M-11 -3h22M-11 6h22M-11 15h14" stroke="#8e3fc4" stroke-width="4" stroke-linecap="round"/>'

def side(w):
    """Aksel z boku, zwrócony w prawo; (0,0) to środek między stopami na wysokości ciała."""
    ph = w['phase'] * 2 * math.pi
    step = math.sin(ph) * 17 if w['phase'] else 0
    s = f'<g transform="translate({w["x"]:.1f} {w["bob"]:.1f}) scale({w["face"]} 1)">'
    s += f'<path d="M-28 306C-80 332 -128 300 -104 246C-92 286 -60 290 -22 268Z" fill="{TAIL}"/>'
    s += ell(-4 - step, 357 - max(0, -step) * .5, 24, 13, '#e873bb')
    s += f'<g transform="rotate({w["lean"]:.1f} 0 350)">'
    for bx, by, ang in [(-32, 172, 14), (-40, 205, -4), (-30, 236, -24)]:
        s += (f'<g transform="translate({bx} {by}) rotate({ang + (6*math.sin(ph*2) if w["phase"] else 0):.1f})"><path d="M0 -11L-44 -10V0H0Z" fill="#d446c6"/><path d="M0 11L-44 10V0H0Z" fill="#4e319c"/>'
              f'<path d="M-44 -10L-70 0L-44 0Z" fill="#ffbfe2"/><path d="M-44 0L-70 0L-44 10Z" fill="#f257cf"/></g>')
    s += ell(0, 304, 44, 54, BODY) + ell(17, 312, 22, 34, BELLY, -8)
    s += ell(10, 214, 68, 60, BODY)
    s += ell(36, 232, 13, 8, TAIL, extra='opacity=".55"')
    if w['happy']: s += f'<path d="M34 208q12 -17 24 0" stroke="{INK}" stroke-width="7" fill="none" stroke-linecap="round"/><path d="M50 234q14 26 24 -6Z" fill="{INK}"/>'
    else: s += f'<circle cx="46" cy="206" r="12" fill="{INK}"/><circle cx="50" cy="202" r="4.2" fill="#fff"/><path d="M52 238q13 8 23 -5" stroke="{INK}" stroke-width="5" fill="none" stroke-linecap="round"/>'
    hand = (46 + 36 * w['reach'], 292 - 26 * w['reach']) if (w['carry'] or w['reach'] > 0) else (14 - step * 1.3, 326)
    if w['happy']: hand = (62, 228)
    if w['carry']: s += f'<g transform="translate({hand[0]+20:.1f} {hand[1]-18:.1f})">{FILE}</g>'
    path = f'M10 282Q{(10+hand[0])/2:.1f} {(282+hand[1])/2+16:.1f} {hand[0]:.1f} {hand[1]:.1f}'
    s += f'<path d="{path}" fill="none" stroke="#e873bb" stroke-width="27" stroke-linecap="round"/><path d="{path}" fill="none" stroke="{LIMB}" stroke-width="22" stroke-linecap="round"/>' + ell(hand[0], hand[1], 15, 14, LIMB)
    s += '</g>' + ell(6 + step, 358 - max(0, step) * .5, 26, 14, LIMB) + '</g>'
    return s

def pose(name, t):
    if name == 'fetch':
        w = walk(t); w['t'] = t; return w
    return ANIMS[name][0](t)

def wrap(body, size):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-40 -50 480 480" width="{size}" height="{size}">{DEFS}{body}</svg>'

def svg(name, t, size=320):
    p = pose(name, t)
    if name == 'fetch':
        rack, pc = scenery(p)
        return wrap(rack + pc + side(p), size)
    return wrap(front(p), size)
