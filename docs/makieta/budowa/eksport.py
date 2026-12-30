"""Klatki Aksela dla prawdziwego instalatora: arkusze PNG (8 w wierszu), 30 klatek na sekundę."""
import io, pathlib, subprocess, sys
from concurrent.futures import ProcessPoolExecutor
from PIL import Image

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rig

OUT, SIZE, FPS = rig.ROOT / 'crates/installer/assets/aksel', 384, 30
NAMES = 'sleep wave idle listen sad badge cover peek weak strong measure lock serious think fetch wait tower error party'.split()

def cell(args):
    svg = rig.svg(args[0], args[1], SIZE)
    png = subprocess.run(['rsvg-convert', '-w', str(SIZE), '-h', str(SIZE)], input=svg.encode(), capture_output=True, check=True).stdout
    return Image.open(io.BytesIO(png)).convert('RGBA')

if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    table = []
    with ProcessPoolExecutor(8) as pool:
        for name in NAMES:
            ts, secs = rig.frames(name, FPS)
            cells = list(pool.map(cell, [(name, t) for t in ts]))
            sheet = Image.new('RGBA', (SIZE * 8, SIZE * ((len(cells) + 7) // 8)), (0, 0, 0, 0))
            for i, c in enumerate(cells): sheet.paste(c, ((i % 8) * SIZE, (i // 8) * SIZE))
            sheet.quantize(255, method=Image.Quantize.FASTOCTREE).save(OUT / f'{name}.png', optimize=True)
            table.append(f'    ("{name}", include_bytes!("../assets/aksel/{name}.png"), {len(cells)}, {str(name in rig.ONCE).lower()}),')
    (rig.ROOT / 'crates/installer/src/klatki.rs').write_text(
        '// Wygenerowane przez docs/makieta/budowa/eksport.py, nie edytuj ręcznie.\n'
        f'pub const SIZE: i32 = {SIZE};\npub const FPS: f64 = {FPS}.0;\n'
        '/// (nazwa, arkusz PNG, liczba klatek, czy grana raz)\n'
        f'pub const ANIMS: [(&str, &[u8], usize, bool); {len(table)}] = [\n' + '\n'.join(table) + '\n];\n')
