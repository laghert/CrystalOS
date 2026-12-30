"""Składa docs/makieta/instalator.html: klatki SVG, pikselowe i z Blendera, czcionki, logo.

    blender -b --factory-startup -P blender_aksel.py -- KAT3D
    python3 zbuduj.py KAT3D KAT_ROBOCZY
"""
import base64, io, json, pathlib, subprocess, sys, urllib.parse
from concurrent.futures import ProcessPoolExecutor
from PIL import Image, ImageFilter, ImageFont, ImageDraw

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rig

ROOT = rig.ROOT
R3D, WORK = map(pathlib.Path, sys.argv[1:3])
FLAT, PIX, XP = 320, 100, 320

def png(svg, size):
    return Image.open(io.BytesIO(subprocess.run(['rsvg-convert', '-w', str(size), '-h', str(size)], input=svg.encode(), capture_output=True, check=True).stdout)).convert('RGBA')

def pixelate(im):
    """Twarda krawędź, ograniczona paleta i ciemny obrys o szerokości piksela."""
    small = im.resize((PIX, PIX), Image.LANCZOS)
    alpha = small.getchannel('A').point(lambda a: 255 if a > 120 else 0)
    rgb = small.convert('RGB').point(lambda v: min(255, round(v / 51) * 51))
    edge = alpha.filter(ImageFilter.MaxFilter(3))
    out = Image.new('RGBA', small.size, (0, 0, 0, 0))
    out.paste(Image.new('RGBA', small.size, (46, 20, 80, 255)), mask=edge)
    out.paste(rgb.convert('RGBA'), mask=alpha)
    return out

def layers(name, t):
    """Rekwizyty 2D, które idą pod i nad renderem 3D."""
    p = rig.pose(name, t)
    if name == 'fetch':
        rack, pc = rig.scenery(p)
        over = ''
        if p['carry']:
            step = __import__('math').sin(p['phase'] * 6.2832) * 17 if p['phase'] else 0
            hx, hy = (46 + 36 * p['reach'], 292 - 26 * p['reach'])
            over = f'<g transform="translate({p["x"] + p["face"] * (hx + 20):.1f} {hy - 18 + p["bob"]:.1f})">{rig.FILE}</g>'
        return rack + pc, over
    back = ''.join(rig.prop(k, a) for k, *a in p['back'])
    shift = p.get('shift', 0)
    over = ''
    for k, *a in p['front']:
        g = rig.prop(k, a)
        over += g if k in ('block', 'board', 'confetti', 'chest', 'z') or not shift else f'<g transform="translate({shift} 0)">{g}</g>'
    return back, over

def cell3d(args):
    name, i, t = args
    im = Image.open(R3D / name / f'{i:03}.png').convert('RGBA')
    under, over = layers(name, t)
    out = Image.new('RGBA', (XP, XP), (0, 0, 0, 0))
    if under: out.alpha_composite(png(rig.wrap(under, XP), XP))
    shadow = Image.new('RGBA', (XP, XP), (0, 0, 0, 0))
    if name != 'fetch':
        ImageDraw.Draw(shadow).ellipse([XP * .24, XP * .84, XP * .76, XP * .9], fill=(10, 10, 60, 90))
        out.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(5)))
    out.alpha_composite(im)
    if over: out.alpha_composite(png(rig.wrap(over, XP), XP))
    return out

def cell2d(args):
    name, i, t = args
    big = png(rig.svg(name, t, FLAT), FLAT)
    return big, pixelate(png(rig.svg(name, t, 400), 400))

def uri(data, mime): return f'data:{mime};base64,' + base64.b64encode(data).decode()

def sheet(cells, size, lossless):
    im = Image.new('RGBA', (size * 8, size * ((len(cells) + 7) // 8)), (0, 0, 0, 0))
    for i, c in enumerate(cells): im.paste(c, ((i % 8) * size, (i // 8) * size))
    b = io.BytesIO(); im.save(b, 'WEBP', lossless=lossless, quality=82, method=4)
    return uri(b.getvalue(), 'image/webp')

def pixel_font():
    """Pikselowa czcionka z polskimi znakami: Liberation Sans (OFL) zrasteryzowana w 16 px bez wygładzania."""
    from fontTools.fontBuilder import FontBuilder
    from fontTools.pens.ttGlyphPen import TTGlyphPen
    src = ImageFont.truetype('/usr/share/fonts/liberation/LiberationSans-Regular.ttf', 16)
    chars = [chr(c) for c in range(32, 127)] + list('ąćęłńóśźżĄĆĘŁŃÓŚŹŻ«»„”“’…–—✓▼▾♥♿•¡ñ')
    order, cmap, glyphs, metrics = ['.notdef'], {}, {}, {'.notdef': (512, 0)}
    glyphs['.notdef'] = TTGlyphPen(None).glyph()
    U, ascent = 64, 13
    for ch in chars:
        name = f'u{ord(ch):04X}'
        mask = Image.new('1', (32, 24), 0)
        ImageDraw.Draw(mask).text((4, ascent), ch, font=src, fill=1, anchor='ls')
        pen = TTGlyphPen(None)
        px = mask.load()
        for y in range(24):
            x = 0
            while x < 32:
                if px[x, y]:
                    x0 = x
                    while x < 32 and px[x, y]: x += 1
                    l, r, top, bot = (x0 - 4) * U, (x - 4) * U, (ascent - y) * U, (ascent - y - 1) * U
                    pen.moveTo((l, bot)); pen.lineTo((l, top)); pen.lineTo((r, top)); pen.lineTo((r, bot)); pen.closePath()
                x += 1
        order.append(name); cmap[ord(ch)] = name; glyphs[name] = pen.glyph()
        metrics[name] = (round(src.getlength(ch)) * U, 0)
    fb = FontBuilder(1024, isTTF=True)
    fb.setupGlyphOrder(order); fb.setupCharacterMap(cmap); fb.setupGlyf(glyphs)
    for n in order: metrics[n] = (metrics[n][0], getattr(glyphs[n], 'xMin', 0))
    fb.setupHorizontalMetrics(metrics); fb.setupHorizontalHeader(ascent=896, descent=-192)
    fb.setupNameTable(dict(familyName='CrystalPixel', styleName='Regular'))
    fb.setupOS2(sTypoAscender=896, sTypoDescender=-192, usWinAscent=896, usWinDescent=192); fb.setupPost()
    b = io.BytesIO(); fb.save(b); return b.getvalue()

def main():
    sheets = {'def': {}, 'w9': {}, 'xp': {}}
    with ProcessPoolExecutor(8) as pool:
        for name in rig.ANIMS:
            ts, secs = rig.frames(name)
            jobs = [(name, i, t) for i, t in enumerate(ts)]
            flat_pix = list(pool.map(cell2d, jobs))
            three = list(pool.map(cell3d, jobs))
            meta = dict(n=len(ts), secs=round(secs, 3))
            if name in rig.ONCE: meta['hold'] = rig.ONCE[name]
            sheets['def'][name] = meta | dict(size=FLAT, src=sheet([f for f, _ in flat_pix], FLAT, False))
            sheets['w9'][name] = meta | dict(size=PIX, src=sheet([p for _, p in flat_pix], PIX, True))
            sheets['xp'][name] = meta | dict(size=XP, src=sheet(three, XP, False))
            print(name, len(ts), flush=True)

    svg_uri = lambda p: 'data:image/svg+xml,' + urllib.parse.quote((ROOT / p).read_text()).replace("'", '%27')
    ll = Image.open(pathlib.Path.home() / 'Assets/LL/LL-wide.png').convert('RGBA')
    ll = ll.crop(ll.getbbox())
    white = Image.new('RGBA', ll.size, (255, 255, 255, 255)); white.putalpha(ll.getchannel('A'))
    white.thumbnail((460, 200)); b = io.BytesIO(); white.save(b, 'PNG')
    face = png(rig.wrap(rig.front(rig.a_idle(0.0)), 192), 192); fb = io.BytesIO(); face.save(fb, 'PNG')
    img = dict(osDark=svg_uri('docs/logo/crystalos/crystalos-wide-na-ciemne.svg'), osLight=svg_uri('docs/logo/crystalos/crystalos-wide-bialy.svg'),
               osPlain=svg_uri('docs/logo/crystalos/crystalos-wide-na-ciemne.svg'), llWhite=uri(b.getvalue(), 'image/png'), face=uri(fb.getvalue(), 'image/png'))

    face_css = lambda fam, data, mime, weight='400 800': f"@font-face{{font-family:{fam};src:url({uri(data, mime)});font-weight:{weight}}}\n"
    fonts = (face_css('CrystalSans', pathlib.Path('/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf').read_bytes(), 'font/ttf', '100 900')
             + face_css('CrystalXP', pathlib.Path('/usr/share/fonts/TTF/OpenSans-Regular.ttf').read_bytes(), 'font/ttf', '400')
             + face_css('CrystalXP', pathlib.Path('/usr/share/fonts/TTF/OpenSans-Bold.ttf').read_bytes(), 'font/ttf', '600 800')
             + face_css('CrystalPixel', pixel_font(), 'font/ttf'))
    html = (HERE / 'szablon.html').read_text()
    for mark, value in [('/*__FONTY__*/', fonts), ('/*__SHEETS__*/{}', json.dumps(sheets)), ('/*__IMG__*/{}', json.dumps(img)),
                        ('/*__GRY__*/', (HERE / 'gry.js').read_text())]:
        assert html.count(mark) == 1, mark
        html = html.replace(mark, value)
    out = HERE.parent / 'instalator.html'
    out.write_text(html)
    print('zapisano', out, round(out.stat().st_size / 1e6, 1), 'MB')

if __name__ == '__main__':
    main()
