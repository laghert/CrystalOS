import base64, pathlib

root = pathlib.Path(__file__).resolve().parents[3]
aksel = 'data:image/png;base64,' + base64.b64encode((root / 'crates/quartz/data/aksel.png').read_bytes()).decode()

P = {
    'home': '<path d="M3 11l9-7 9 7"/><path d="M5 10v10h14V10"/>',
    'down': '<path d="M12 4v11"/><path d="M7 11l5 5 5-5"/><path d="M5 20h14"/>',
    'wrench': '<path d="M14.5 6.5a4 4 0 0 0 5 5L11 20a2.1 2.1 0 0 1-3-3z"/><path d="M14.5 6.5a4 4 0 0 1 4-3l-2.5 2.5.5 2.500 2.500.5 2-2.500"/>',
    'clock': '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.500V12l3 2"/>',
    'chip': '<rect x="6" y="6" width="12" height="12" rx="3"/><path d="M9 2v3M15 2v3M9 19v3M15 19v3M2 9h3M2 15h3M19 9h3M19 15h3"/>',
    'check': '<path d="M5 12.5l4.5 4.5L19 7.500"/>',
    'shield': '<path d="M12 3l7 3v6c0 4.500-3 7.500-7 9-4-1.500-7-4.500-7-9V6z"/>',
    'file': '<path d="M7 3h7l5 5v13H7z"/><path d="M14 3v5h5"/>',
    'folder': '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
    'grid': '<rect x="4" y="4" width="6.500" height="6.500" rx="2"/><rect x="13.500" y="4" width="6.500" height="6.500" rx="2"/><rect x="4" y="13.500" width="6.500" height="6.500" rx="2"/><rect x="13.500" y="13.500" width="6.500" height="6.500" rx="2"/>',
    'undo': '<path d="M8 5L3.500 9.500 8 14"/><path d="M4 9.500h10a6 6 0 0 1 0 12h-3"/>',
    'wifi': '<path d="M3 9.500a13 13 0 0 1 18 0"/><path d="M6.500 13a8 8 0 0 1 11 0"/><path d="M10 16.500a3 3 0 0 1 4 0"/><circle cx="12" cy="19.500" r=".6"/>',
    'screen': '<rect x="3" y="4" width="18" height="13" rx="2.500"/><path d="M9 21h6M12 17v4"/>',
    'sound': '<path d="M4 10v4h4l5 4V6L8 10z"/><path d="M16.500 9a4 4 0 0 1 0 6"/>',
    'alert': '<path d="M12 4l9 16H3z"/><path d="M12 10v4M12 17.500v.1"/>',
    'chev': '<path d="M9 5l7 7-7 7"/>',
    'x': '<path d="M6 6l12 12M18 6L6 18"/>',
    'dots': '<circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/>',
}

def ic(name, size=18):
    return f'<svg width="{size}" height="{size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{P[name]}</svg>'

def tile(name, color, size=30):
    return f'<span class="tile {color}" style="width:{size}px;height:{size}px">{ic(name, int(size * .6))}</span>'

GEM = '''<svg class="gem" viewBox="0 0 120 120"><defs>
<linearGradient id="g1" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#e3c6ff"/><stop offset="1" stop-color="#9a5cf0"/></linearGradient>
<linearGradient id="g2" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#b884ff"/><stop offset="1" stop-color="#5b2bb5"/></linearGradient></defs>
<path d="M60 8l34 26v44L60 112 26 78V34z" fill="url(#g2)"/><path d="M60 8l34 26-34 14-34-14z" fill="url(#g1)"/>
<path d="M60 48v64L26 78V34z" fill="#fff" opacity=".12"/><path d="M60 48l34-14v44L60 112z" fill="#000" opacity=".14"/>
<path d="M60 8v40" stroke="#fff" stroke-opacity=".55"/></svg>'''

APP = '<div class="appicon {cls}"><i></i></div>'
LIGHTS = '<span class="lights"><i></i><i></i><i></i></span>'

def amethyst(body, footer='', back=False):
    return f'''<div class="win am">{LIGHTS}{'<span class="back">' + ic('chev', 16) + '</span>' if back else ''}
<div class="am-body">{body}</div>{'<footer>' + footer + '</footer>' if footer else ''}</div>'''

def row(icon, title, sub, right=''):
    return f'<div class="row">{icon}<div class="txt"><b>{title}</b><small>{sub}</small></div><div class="right">{right}</div></div>'

def group(*rows):
    return '<div class="group">' + ''.join(rows) + '</div>'

def kv(k, v):
    return f'<div class="kv"><span>{k}</span><b>{v}</b></div>'

ring = lambda pct: f'''<svg class="ring" viewBox="0 0 160 160"><circle cx="80" cy="80" r="74" class="track"/>
<circle cx="80" cy="80" r="74" class="fill" stroke-dasharray="{465 * pct / 100:.0f} 465"/></svg>'''

FOLDER = """<svg class="folder" viewBox="0 0 128 108"><defs>
<linearGradient id="fb" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3f8fe6"/><stop offset="1" stop-color="#2566bd"/></linearGradient>
<linearGradient id="ff" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8fcbff"/><stop offset="1" stop-color="#4a97ee"/></linearGradient></defs>
<path d="M8 20a10 10 0 0 1 10-10h27c4 0 6 1 9 4l6 6h50a10 10 0 0 1 10 10v56a10 10 0 0 1-10 10H18A10 10 0 0 1 8 86z" fill="url(#fb)"/>
<g class="front"><rect x="8" y="32" width="112" height="64" rx="10" fill="url(#ff)"/><rect x="9" y="33" width="110" height="2" rx="1" fill="#fff" opacity=".55"/>
<g fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" opacity=".9"><rect x="49" y="49" width="12" height="12" rx="4"/><rect x="67" y="49" width="12" height="12" rx="4"/><rect x="49" y="67" width="12" height="12" rx="4"/><rect x="67" y="67" width="12" height="12" rx="4"/></g></g></svg>"""

DRAG = f"""<div class="win dmg">{LIGHTS}<div class="dmg-title">Próbny Program<small>1.0 · AppImage · 56 kB</small></div>
<div class="stage"><div class="slot"><div class="ghost"></div><div class="drag" tabindex="0">{APP.format(cls="big")}</div><b>Próbny Program</b></div>
<div class="flow"><i></i><i></i><i></i></div>
<div class="slot target"><div class="halo"></div>{FOLDER}<span class="badge">{ic("check", 22)}</span><b>Aplikacje</b></div></div>
<p class="hint">Przeciągnij ikonę do Aplikacji, żeby zainstalować</p>
<footer><p class="trust">{ic("shield", 15)}Plik spoza Sklepu. Instaluj, jeśli mu ufasz.</p><span class="sp"></span><a class="link">Uruchom raz</a><button class="btn kbd">Zainstaluj</button></footer></div>"""

DRAG_CSS = """
.dmg{width:600px;height:420px;display:flex;flex-direction:column;background:radial-gradient(120% 90% at 50% 0,rgba(120,140,255,.10),transparent 60%),var(--bg)}
.dmg>.lights{position:absolute;left:18px;top:18px}
.dmg-title{text-align:center;font-weight:700;font-size:14px;padding-top:14px}.dmg-title small{display:block;font-weight:500;font-size:11px;color:var(--dim)}
.stage{flex:1;display:flex;align-items:center;justify-content:center;gap:34px}
.slot{position:relative;width:156px;height:172px;display:flex;flex-direction:column;align-items:center;justify-content:flex-end;gap:14px}.slot b{font-weight:600}
.ghost{position:absolute;top:21px;width:104px;height:104px;border-radius:25px;border:1.5px dashed var(--line);opacity:0;transition:.2s}
.drag{position:relative;z-index:3;cursor:grab;touch-action:none;margin-bottom:5px;border-radius:25px;transition:transform .45s cubic-bezier(.2,1.3,.4,1),filter .2s,opacity .3s;outline:none}
.drag:active{cursor:grabbing}.held .drag{transition:filter .2s;filter:drop-shadow(0 22px 26px rgba(0,0,0,.45))}.held .ghost{opacity:1}
.flow{display:flex;margin-bottom:5px;color:var(--dim)}.flow i{width:11px;height:11px;border-top:2.5px solid;border-right:2.5px solid;border-radius:2px;transform:rotate(45deg);margin:0 3px;opacity:.2;animation:flow 1.5s infinite}
.flow i:nth-child(2){animation-delay:.18s}.flow i:nth-child(3){animation-delay:.36s}@keyframes flow{30%{opacity:.95}}
.folder{width:128px;height:108px;margin-bottom:8px;filter:drop-shadow(0 12px 18px rgba(30,100,200,.35));transition:transform .25s cubic-bezier(.2,1.4,.4,1)}
.folder .front{transform-origin:50% 100%;transition:transform .25s}
.halo{position:absolute;inset:-6px -10px -10px;border-radius:26px;background:rgba(74,151,238,.14);box-shadow:inset 0 0 0 1.5px rgba(74,151,238,.55);opacity:0;transform:scale(.92);transition:.22s}
.over .halo{opacity:1;transform:none}.over .folder{transform:scale(1.08)}.over .folder .front{transform:perspective(300px) rotateX(-18deg)}
.target .badge{right:14px;top:96px;bottom:auto;opacity:0;transform:scale(.4);transition:.35s cubic-bezier(.2,1.6,.4,1)}
.installed .target .badge{opacity:1;transform:none}.installed .drag{opacity:0;pointer-events:none}.installed .flow{visibility:hidden}
.hint{text-align:center;color:var(--dim);padding-bottom:18px}
.dmg footer .trust{margin:0}
.kbd{margin-left:6px}
@media (prefers-reduced-motion:reduce){.flow i{animation:none;opacity:.6}}
"""

DRAG_JS = """
document.querySelectorAll('.dmg').forEach(w=>{const d=w.querySelector('.drag'),t=w.querySelector('.target'),h=w.querySelector('.hint'),text=h.textContent;let s=null;
const over=()=>{const a=d.getBoundingClientRect(),b=t.getBoundingClientRect(),x=a.x+a.width/2,y=a.y+a.height/2;return x>b.x-20&&x<b.right+20&&y>b.y-20&&y<b.bottom+20};
const done=()=>{w.classList.remove('held','over');w.classList.add('installed');h.textContent='Gotowe. Próbny Program jest w Aplikacjach.';setTimeout(()=>{w.classList.remove('installed');d.style.transform='';h.textContent=text},3200)};
const drop=()=>{const a=d.getBoundingClientRect(),f=t.querySelector('.folder').getBoundingClientRect(),m=new DOMMatrix(getComputedStyle(d).transform);
d.style.transform=`translate(${m.m41+f.x+f.width/2-a.x-a.width/2}px,${m.m42+f.y+f.height/2-a.y-a.height/2}px) scale(.3)`;setTimeout(done,330)};
d.addEventListener('pointerdown',e=>{s=[e.clientX,e.clientY];d.setPointerCapture(e.pointerId);w.classList.add('held')});
d.addEventListener('pointermove',e=>{if(!s)return;d.style.transform=`translate(${e.clientX-s[0]}px,${e.clientY-s[1]}px) scale(1.06)`;w.classList.toggle('over',over())});
d.addEventListener('pointerup',()=>{if(!s)return;s=null;const hit=over();w.classList.remove('held');if(hit)drop();else{w.classList.remove('over');d.style.transform=''}});
w.querySelector('.kbd').addEventListener('click',()=>{w.classList.add('over');drop()})});
"""

A = [
 ('Uruchomiony sam', amethyst(f'''<div class="drop">{GEM}<h1>Zainstaluj program z pliku</h1>
<p>Upuść plik w tym oknie<br>albo otwórz go dwuklikiem w Plikach.</p><button class="btn pri">Wybierz plik…</button>
<div class="chips"><span>AppImage</span><span>Flatpak</span><span>deb</span><span>rpm</span><span>exe</span></div></div>''',
  f'<a class="nav">{tile("grid", "violet", 26)}Zainstalowane z plików<em>3</em>{ic("chev", 14)}</a>')),
 ('Po dwukliku na plik: przeciągnij ikonę', DRAG),
 ('Instalowanie', amethyst(f'<div class="mid"><div class="progress">{ring(62)}{APP.format(cls="big")}</div><h2>Instaluję Próbny Program</h2><p class="sub">Dodaję do menu programów…</p></div>',
  '<span class="sp"></span><button class="btn">Anuluj</button><span class="sp"></span>')),
 ('Gotowe', amethyst(f'<div class="mid"><div class="done">{APP.format(cls="big")}<span class="badge">{ic("check", 22)}</span></div><h2>Próbny Program jest gotowy</h2><p class="sub">Znajdziesz go w menu programów.</p>' +
  group('<div class="kv"><span>Przypnij do docka</span><i class="switch on"></i></div>') + '</div>',
  '<span class="sp"></span><button class="btn">Zamknij</button><button class="btn pri">Otwórz</button>')),
 ('Zainstalowane z plików', amethyst('<h2 class="left">Zainstalowane z plików</h2><p class="sub left">Programy ze Sklepu są w Sklepie.</p>' +
  group(row(APP.format(cls='sm'), 'Próbny Program', 'AppImage · 56 kB · dziś', f'<span class="more">{ic("dots")}</span>'),
        row(APP.format(cls='sm c2'), 'GIMP', 'Flatpak · 412 MB · wczoraj', f'<span class="more">{ic("dots")}</span>'),
        row(APP.format(cls='sm c3'), 'Discord', 'deb · 310 MB · 24 grudnia', '<button class="btn small danger">Odinstaluj</button>')), back=True)),
 ('Gdy się nie uda', amethyst(f'<div class="mid"><span class="bigmark">{ic("alert", 40)}</span><h2>Nie udało się zainstalować</h2><p class="sub">Plik jest uszkodzony albo niepełny.<br>Pobierz go jeszcze raz. Nic się nie zmieniło.</p><a class="link">Pokaż szczegóły</a></div>',
  '<span class="sp"></span><button class="btn">Zamknij</button><button class="btn pri">Wybierz inny plik</button>')),
]

SIDE = [('home', 'blue', 'Stan'), ('down', 'green', 'Aktualizacje'), ('wrench', 'orange', 'Naprawa'), ('clock', 'violet', 'Kopie plików'), ('chip', 'gray', 'Sprzęt')]

def quartz(active, body, badge=None, sheet=''):
    items = ''.join(f'<a class="{"on" if n == active else ""}">{tile(i, c, 24)}<span>{n}</span>{"<em>" + badge + "</em>" if badge and n == "Aktualizacje" else ""}</a>' for i, c, n in SIDE)
    return f'''<div class="win qz {"dimmed" if sheet else ""}"><aside>{LIGHTS}{items}<div class="ver"><b>CrystalOS 45</b><small>45.20261230</small></div></aside>
<section>{body}</section>{sheet}</div>'''

def head(title, sub, right=''):
    return f'<div class="head"><div><h1>{title}</h1><p>{sub}</p></div>{right}</div>'

ok = f'<span class="state ok">{ic("check", 14)}Aktualne</span>'
chev = f'<span class="chev">{ic("chev", 14)}</span>'

status = f'''<div class="hero"><img src="{aksel}" alt="Aksel"><div><h1>Wszystko gra</h1><p>Sprawdziłem przed chwilą. Nie musisz nic robić.</p></div><button class="btn">Sprawdź ponownie</button></div>''' + group(
    row(tile('down', 'green'), 'System', 'Wersja z 30 grudnia', ok),
    row(tile('grid', 'blue'), 'Programy', '24 zainstalowane', ok),
    row(tile('clock', 'violet'), 'Kopia plików', 'Dziś o 09:00', chev),
    row(tile('chip', 'gray'), 'Sprzęt', 'Sterowniki działają', chev)) + '<h3>Ostatnio</h3>' + group(
    kv('Zainstalowano Próbny Program', 'dziś, 13:24'), kv('System zaktualizowany', 'dziś, 02:10'))

updates = head('Aktualizacje', '3 rzeczy do pobrania · 673 MB', '<button class="btn pri">Aktualizuj wszystko</button>') + '<h3>System</h3>' + group(
    row(tile('down', 'green', 36), 'CrystalOS 45.20261230', 'Nowe Ustawienia, kolorowe przyciski okien, poprawka Wi-Fi', '<span class="size">612 MB</span>')) + '<h3>Programy</h3>' + group(
    row(APP.format(cls='sm c2'), 'Amethyst', 'Nowy wygląd instalatora', '<span class="size">4 MB</span>'),
    row(APP.format(cls='sm c3'), 'Discord', 'Poprawki błędów', '<span class="size">57 MB</span>')) + f'<p class="trust">{ic("undo", 15)}Coś pójdzie nie tak? Zawsze wrócisz do poprzedniej wersji.</p>'

def step(state, text, extra=''):
    mark = ic('check', 13) if state == 'ok' else ''
    return f'<div class="step {state}"><i>{mark}</i><span>{text}</span><small>{extra}</small></div>'

running = head('Aktualizuję', 'Możesz dalej pracować.') + '''<div class="card big-progress"><div class="pct"><b>61%</b><span>412 z 673 MB · 4,8 MB/s</span></div><div class="bar"><i style="width:61%"></i></div></div>''' + group(
    step('ok', 'Sprawdzenie nowej wersji'), step('now', 'Pobieranie', 'zostało ok. 1 min'), step('', 'Przygotowanie'), step('', 'Restart, gdy zechcesz'))

def card(icon, color, title, sub):
    return f'<div class="card choice">{tile(icon, color, 40)}<b>{title}</b><small>{sub}</small></div>'

repair = head('Co nie działa?', 'Wybierz, a ja sprawdzę. Zanim coś zmienię, zapytam.') + '<div class="cards">' + \
    card('undo', 'blue', 'Zepsuło się po aktualizacji', 'Wróć do poprzedniej wersji') + card('wifi', 'green', 'Internet lub Wi-Fi', 'Sieć i sterowniki') + \
    card('screen', 'violet', 'Pulpit wygląda dziwnie', 'Przywróć ustawienia, z kopią') + card('sound', 'orange', 'Nie ma dźwięku', 'Głośniki i mikrofon') + \
    card('file', 'gray', 'Zniknął plik', 'Odzyskaj z kopii') + card('wrench', 'gray', 'Coś innego', 'Pełne sprawdzenie') + '</div>'

backups = head('Kopie plików', 'Robią się same, raz dziennie.', '<button class="btn">Zrób teraz</button>') + '''<div class="timeline">''' + \
    ''.join(f'<span class="{c}"><i></i>{d}</span>' for d, c in [('24', ''), ('25', ''), ('26', ''), ('27', ''), ('28', ''), ('29', 'on'), ('30', '')]) + '</div><h3>29 grudnia, 09:00</h3>' + group(
    row(tile('folder', 'blue', 36), 'Dokumenty', '12 zmienionych plików', chev), row(tile('folder', 'violet', 36), 'Obrazy', 'bez zmian', chev),
    row(tile('file', 'gray', 36), 'plan.odt', 'usunięty 30 grudnia', '<button class="btn small">Przywróć</button>'))

hardware = head('Sprzęt', 'Wszystkie urządzenia mają sterowniki.') + group(
    row(tile('screen', 'green', 36), 'NVIDIA GeForce RTX 3090', 'Sterownik 620.85', ok), row(tile('wifi', 'blue', 36), 'Karta Wi-Fi', 'Działa', ok),
    row(tile('sound', 'violet', 36), 'Dźwięk', 'Działa', ok), row(tile('chip', 'gray', 36), 'Oprogramowanie płyty głównej', 'Jest nowsze', '<button class="btn small">Zobacz</button>'))

sheet = f'<div class="sheet">{tile("undo", "orange", 52)}<h2>Wrócić do wersji z 29 grudnia?</h2><p class="sub">Zadziała po restarcie. Twoje pliki i programy zostają.</p><div class="actions"><button class="btn">Anuluj</button><button class="btn pri">Wróć</button></div></div>'

Q = [('Stan', quartz('Stan', status)), ('Są aktualizacje', quartz('Aktualizacje', updates, '3')), ('W trakcie', quartz('Aktualizacje', running, '3')),
     ('Naprawa', quartz('Naprawa', repair)), ('Kopie plików', quartz('Kopie plików', backups)), ('Sprzęt', quartz('Sprzęt', hardware)),
     ('Pytanie przed zmianą', quartz('Naprawa', repair, sheet=sheet))]

css = '''
*{box-sizing:border-box;margin:0;padding:0}
:root{--page:#08090c;--bg:#17181d;--side:#1f2027;--card:#22242c;--line:rgba(255,255,255,.075);--fill:rgba(255,255,255,.09);--fg:#f4f4f7;--dim:#9a9dab;--shadow:0 30px 70px rgba(0,0,0,.55),0 0 0 1px rgba(255,255,255,.09),inset 0 1px 0 rgba(255,255,255,.05)}
body.light{--page:#d9dbe3;--bg:#f5f5f8;--side:#e9eaf0;--card:#fff;--line:rgba(20,23,31,.08);--fill:rgba(20,23,31,.07);--fg:#16181f;--dim:#6a6f7f;--shadow:0 30px 70px rgba(20,23,40,.22),0 0 0 1px rgba(20,23,31,.1)}
body{background:var(--page);color:var(--fg);font:13px/1.4 Inter,"Inter Variable",system-ui,sans-serif;padding:40px 32px 80px;-webkit-font-smoothing:antialiased}
.top{display:flex;justify-content:space-between;align-items:center;max-width:960px;margin:0 auto 8px}
.top h1{font-size:26px;letter-spacing:-.02em}
h4{max-width:960px;margin:56px auto 6px;font-size:20px;letter-spacing:-.02em}
h4+p{max-width:960px;margin:0 auto;color:var(--dim)}
.shots{display:flex;flex-wrap:wrap;justify-content:center;gap:36px 32px;margin-top:24px}
figcaption{color:var(--dim);font-weight:600;margin-bottom:12px;text-align:center}
.win{position:relative;background:var(--bg);border-radius:18px;box-shadow:var(--shadow);overflow:hidden}
.lights{display:flex;gap:8px;height:12px}.lights i{width:12px;height:12px;border-radius:50%;background:#ff5f57}.lights i:nth-child(2){background:#febc2e}.lights i:nth-child(3){background:#28c840}
h1{font-size:22px;font-weight:700;letter-spacing:-.022em}h2{font-size:19px;font-weight:700;letter-spacing:-.018em;margin-top:18px}
h3{font-size:12px;font-weight:600;color:var(--dim);margin:18px 4px 8px}
.sub{color:var(--dim);margin-top:4px}
.btn{font:600 13px Inter,system-ui,sans-serif;height:34px;padding:0 18px;border:0;border-radius:10px;background:var(--fill);color:var(--fg);white-space:nowrap}
.btn.pri{background:linear-gradient(#4592f0,#2f7ae0);color:#fff;box-shadow:inset 0 1px 0 rgba(255,255,255,.22),0 2px 8px rgba(47,122,224,.35)}
.btn.small{height:28px;padding:0 12px;border-radius:8px;font-size:12px}.btn.danger{color:#ff6b63}
.link{color:#4a9bff;font-weight:600}
.group{width:100%;background:var(--card);border-radius:14px;box-shadow:0 0 0 1px var(--line);overflow:hidden;text-align:left}
.group>*+*{border-top:1px solid var(--line)}
.row{display:flex;align-items:center;gap:12px;padding:11px 14px;min-height:58px}
.txt{display:flex;flex-direction:column;min-width:0}.txt b{font-weight:600}.txt small{color:var(--dim);font-size:12px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.right{margin-left:auto;display:flex;align-items:center;color:var(--dim)}
.kv{display:flex;justify-content:space-between;align-items:center;padding:0 14px;height:40px}.kv span{color:var(--dim)}.kv b{font-weight:600}
.tile{display:inline-grid;place-items:center;flex:none;border-radius:30%;color:#fff;box-shadow:inset 0 1px 0 rgba(255,255,255,.25)}
.blue{background:linear-gradient(#55a6ff,#2a72e5)}.green{background:linear-gradient(#4fd08a,#1f9d5c)}.orange{background:linear-gradient(#ffb04d,#ea7317)}.violet{background:linear-gradient(#b58cff,#7a48d8)}.gray{background:linear-gradient(#9da1b0,#656a7a)}
.appicon{display:grid;place-items:center;flex:none;background:linear-gradient(160deg,#48b385,#1f6e4d);box-shadow:inset 0 1px 0 rgba(255,255,255,.3),0 10px 24px rgba(0,0,0,.3)}
.appicon i{width:52%;height:52%;border-radius:50%;background:radial-gradient(circle at 35% 30%,#fff,#dfeee7)}
.appicon.big{width:104px;height:104px;border-radius:25px}.appicon.sm{width:36px;height:36px;border-radius:9px;box-shadow:inset 0 1px 0 rgba(255,255,255,.3)}
.appicon.c2{background:linear-gradient(160deg,#b08bff,#6236c4)}.appicon.c3{background:linear-gradient(160deg,#7c8cff,#3d4ccf)}
.am{width:440px;height:560px;display:flex;flex-direction:column}
.am>.lights{position:absolute;left:18px;top:18px}
.back{position:absolute;left:92px;top:13px;transform:rotate(180deg);color:var(--dim)}
.am-body{flex:1;display:flex;flex-direction:column;align-items:center;text-align:center;padding:52px 28px 16px;min-height:0}
.mid{flex:1;display:flex;flex-direction:column;align-items:center;justify-content:center;width:100%}
.mid .group{margin-top:22px}
footer{display:flex;align-items:center;gap:8px;padding:14px 20px;border-top:1px solid var(--line)}.sp{flex:1}
.drop{flex:1;width:100%;display:flex;flex-direction:column;align-items:center;justify-content:center;border-radius:16px;background:radial-gradient(circle at 50% 28%,rgba(154,92,240,.17),transparent 58%)}
.gem{width:104px;height:104px;filter:drop-shadow(0 14px 22px rgba(122,72,216,.45));margin-bottom:22px}
.drop p{color:var(--dim);margin:8px 0 22px}
.chips{display:flex;gap:6px;margin-top:28px}.chips span{font-size:11px;color:var(--dim);padding:3px 9px;border-radius:20px;box-shadow:inset 0 0 0 1px var(--line)}
.nav{flex:1;display:flex;align-items:center;gap:10px;font-weight:600}.nav em{margin-left:auto;font-style:normal;color:var(--dim)}.nav svg:last-child{color:var(--dim)}
.am-body .group{margin-top:22px}
.trust{display:flex;align-items:center;gap:8px;color:var(--dim);font-size:12px;margin-top:14px;text-align:left}.trust svg{flex:none}
.progress{position:relative;width:160px;height:160px;display:grid;place-items:center}
.ring{position:absolute;inset:0;transform:rotate(-90deg)}.ring circle{fill:none;stroke-width:6;stroke-linecap:round}.ring .track{stroke:var(--fill)}.ring .fill{stroke:#3b8af0}
.done{position:relative}.badge{position:absolute;right:-10px;bottom:-10px;width:38px;height:38px;border-radius:50%;display:grid;place-items:center;color:#fff;background:linear-gradient(#4fd08a,#1f9d5c);border:4px solid var(--bg)}
.switch{width:38px;height:22px;border-radius:20px;background:var(--fill);position:relative}.switch.on{background:#3b8af0}.switch:after{content:"";position:absolute;width:18px;height:18px;border-radius:50%;background:#fff;top:2px;left:2px;box-shadow:0 1px 3px rgba(0,0,0,.3)}.switch.on:after{left:18px}
.left{align-self:flex-start;text-align:left}h2.left{margin-top:4px}
.bigmark{width:84px;height:84px;border-radius:50%;display:grid;place-items:center;color:#ff9f43;background:rgba(255,159,67,.14)}
.mid>.link{margin-top:16px}
.qz{width:900px;height:600px;display:flex;text-align:left}
aside{width:216px;margin:8px;border-radius:12px;background:var(--side);padding:12px 10px;display:flex;flex-direction:column;gap:2px;box-shadow:inset 0 0 0 1px var(--line)}
aside .lights{margin:0 0 22px 6px}
aside a{display:flex;align-items:center;gap:10px;padding:6px 8px;border-radius:8px;font-weight:500}aside a.on{background:var(--fill);font-weight:600}
aside em{margin-left:auto;font-style:normal;font-size:11px;font-weight:700;background:#3b8af0;color:#fff;border-radius:10px;padding:0 7px}
.ver{margin-top:auto;padding:8px;display:flex;flex-direction:column}.ver small{color:var(--dim);font-size:11px}
section{flex:1;padding:30px 36px 24px 28px;overflow:hidden}
.head{display:flex;justify-content:space-between;align-items:center;margin-bottom:22px}.head p{color:var(--dim);margin-top:2px}
.hero{display:flex;align-items:center;gap:18px;padding:18px 20px;border-radius:16px;margin-bottom:18px;background:linear-gradient(120deg,rgba(46,194,126,.20),rgba(46,194,126,.04));box-shadow:inset 0 0 0 1px rgba(46,194,126,.25)}
.hero img{width:86px;height:86px;object-fit:contain}.hero p{color:var(--dim)}.hero .btn{margin-left:auto}
.state{display:flex;align-items:center;gap:5px;font-weight:600;font-size:12px}.state.ok{color:#2fbd78}
.chev{color:var(--dim)}.size{font-variant-numeric:tabular-nums}
.card{background:var(--card);border-radius:14px;box-shadow:0 0 0 1px var(--line)}
.big-progress{padding:20px;margin-bottom:16px}.pct{display:flex;align-items:baseline;justify-content:space-between;margin-bottom:12px;font-variant-numeric:tabular-nums}.pct b{font-size:34px;letter-spacing:-.03em}.pct span{color:var(--dim)}
.bar{height:8px;border-radius:8px;background:var(--fill);overflow:hidden}.bar i{display:block;height:100%;border-radius:8px;background:linear-gradient(90deg,#2f7ae0,#66b0ff)}
.step{display:flex;align-items:center;gap:12px;height:46px;padding:0 14px;color:var(--dim)}.step i{width:20px;height:20px;border-radius:50%;box-shadow:inset 0 0 0 2px var(--fill);display:grid;place-items:center}
.step.ok{color:var(--fg)}.step.ok i{background:#2fbd78;box-shadow:none;color:#fff}.step.now{color:var(--fg);font-weight:600}.step.now i{box-shadow:inset 0 0 0 3px #3b8af0}.step small{margin-left:auto;font-weight:400;color:var(--dim)}
.cards{display:grid;grid-template-columns:repeat(3,1fr);gap:12px}.choice{padding:16px;height:148px;display:flex;flex-direction:column}.choice b{margin-top:auto;font-weight:600;line-height:1.3}.choice small{color:var(--dim);font-size:12px;margin-top:3px}
.timeline{display:flex;justify-content:space-between;padding:14px 26px;background:var(--card);border-radius:14px;box-shadow:0 0 0 1px var(--line)}
.timeline span{display:flex;flex-direction:column;align-items:center;gap:8px;color:var(--dim);font-weight:600}.timeline i{width:10px;height:10px;border-radius:50%;background:var(--fill)}.timeline .on{color:var(--fg)}.timeline .on i{background:#3b8af0;box-shadow:0 0 0 5px rgba(59,138,240,.25)}
.dimmed section,.dimmed aside{filter:brightness(.45)}
.sheet{position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);width:360px;padding:26px;border-radius:20px;background:var(--card);box-shadow:var(--shadow);display:flex;flex-direction:column;align-items:center;text-align:center}
.actions{display:flex;gap:10px;margin-top:22px;width:100%}.actions .btn{flex:1}
'''

def shots(items):
    return '<div class="shots">' + ''.join(f'<figure><figcaption>{t}</figcaption>{w}</figure>' for t, w in items) + '</div>'

html = f'''<!doctype html><html lang="pl"><meta charset="utf-8"><title>Quartz i Amethyst — makiety</title><style>{css}{DRAG_CSS}</style><body>
<div class="top"><h1>Quartz i Amethyst</h1><button class="btn" onclick="document.body.classList.toggle('light')">Jasny / ciemny</button></div>
<h4>Amethyst</h4><p>Małe okno, jedna rzecz naraz: plik, decyzja, gotowe.</p>{shots(A)}
<h4>Quartz</h4><p>Panel boczny, jeden przycisk tam, gdzie coś trzeba zrobić.</p>{shots(Q)}<script>{DRAG_JS}</script></body></html>'''
pathlib.Path(__file__).with_name('makiety.html').write_text(html)
print(len(html))
