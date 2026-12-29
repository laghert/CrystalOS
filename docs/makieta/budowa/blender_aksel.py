"""Aksel w prymitywnym 3D: te same pozy co w SVG. blender -b -P blender_aksel.py -- KATALOG [anim ...]"""
import bpy, bmesh, math, os, sys
from mathutils import Vector, Matrix
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rig

args = sys.argv[sys.argv.index('--') + 1:]
OUT, names = args[0], args[1:] or list(rig.ANIMS)

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = 'BLENDER_EEVEE'
sc.render.resolution_x = sc.render.resolution_y = 320
sc.render.film_transparent = True
sc.render.image_settings.color_mode = 'RGBA'
sc.view_settings.view_transform = 'Standard'
sc.eevee.taa_render_samples = 24

def lin(h):
    c = [int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return [x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4 for x in c] + [1]

mats = {}
def mat(h, rough=.28):
    if h not in mats:
        m = bpy.data.materials.new(h); m.use_nodes = True
        b = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
        b.inputs['Base Color'].default_value = lin(h); b.inputs['Roughness'].default_value = rough
        mats[h] = m
    return mats[h]

cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam); sc.camera = cam
cam.data.type = 'ORTHO'; cam.data.ortho_scale = 4.8
cam.location = (0, -10, 2.1); cam.rotation_euler = (math.pi / 2, 0, 0)
for name, energy, rot in [('key', 2.6, (48, -28, 0)), ('fill', .8, (65, 45, 0)), ('rim', 1.6, (-50, 10, 0))]:
    l = bpy.data.lights.new(name, 'SUN'); l.energy = energy; l.angle = .3
    o = bpy.data.objects.new(name, l); sc.collection.objects.link(o); o.rotation_euler = [math.radians(a) for a in rot]
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True
bg = next(n for n in w.node_tree.nodes if n.type == 'BACKGROUND'); bg.inputs[0].default_value = (.55, .65, 1, 1); bg.inputs[1].default_value = .35

def mesh_sphere():
    bm = bmesh.new(); bmesh.ops.create_uvsphere(bm, u_segments=32, v_segments=20, radius=1)
    me = bpy.data.meshes.new('s'); bm.to_mesh(me); bm.free()
    for p in me.polygons: p.use_smooth = True
    me.materials.append(None); return me
def mesh_prism(tip):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=6, radius1=1, radius2=0 if tip else 1, depth=1)
    me = bpy.data.meshes.new('c'); bm.to_mesh(me); bm.free(); me.materials.append(None); return me
SPHERE, PRISM, TIP = mesh_sphere(), mesh_prism(False), mesh_prism(True)

temp = []
def obj(me, h, loc, scale, rot=None, rough=.28):
    o = bpy.data.objects.new('o', me); sc.collection.objects.link(o)
    o.material_slots[0].link = 'OBJECT'; o.material_slots[0].material = mat(h, rough)
    o.location = loc; o.scale = scale
    if rot is not None:
        o.rotation_mode = 'QUATERNION'; o.rotation_quaternion = rot
    temp.append(o); return o
def tube(points, h, radii):
    cu = bpy.data.curves.new('t', 'CURVE'); cu.dimensions = '3D'; cu.bevel_depth = 1; cu.bevel_resolution = 6; cu.use_fill_caps = True
    sp = cu.splines.new('BEZIER'); sp.bezier_points.add(len(points) - 1)
    for bp, co, r in zip(sp.bezier_points, points, radii):
        bp.co = co; bp.radius = r; bp.handle_left_type = bp.handle_right_type = 'AUTO'
    o = bpy.data.objects.new('t', cu); sc.collection.objects.link(o); cu.materials.append(mat(h)); temp.append(o)
    for co, r in ((points[0], radii[0]), (points[-1], radii[-1])): obj(SPHERE, h, co, (r, r, r))
    return o

def rotp(x, y, deg, cx, cy):
    a = math.radians(deg); dx, dy = x - cx, y - cy
    return cx + dx * math.cos(a) - dy * math.sin(a), cy + dx * math.sin(a) + dy * math.cos(a)
def V(x, y, d=0.0): return Vector(((x - 200) / 100, -d / 100, (400 - y) / 100))

class Xf:
    """Te same przekształcenia co w SVG: głowa, przysiad, podskok."""
    def __init__(self, p, head=False):
        self.p, self.head = p, head
    def __call__(self, x, y, d=0.0):
        p = self.p
        if self.head:
            x, y = rotp(x, y, p['head'], 200, 270); x += p['hx']; y += p['hy']
        sq = p['sq']
        x = 200 + (x - 200) * (2 - sq); y = 368 + (y - 368) * sq
        return V(x + p.get('shift', 0), y + p['dy'], d)
    def ball(self, x, y, d, rx, rz, ry, h, rot=0, rough=.28):
        sq = self.p['sq']
        q = Matrix.Rotation(math.radians(rot + (self.p['head'] if self.head else 0)), 4, 'Y').to_quaternion()
        return obj(SPHERE, h, self(x, y, d), (rx / 100 * (2 - sq), ry / 100, rz / 100 * sq), q, rough)

def crystal(T, bx, by, ang, d, length, side_col):
    a = math.radians(ang); dx, dy = math.cos(a), math.sin(a)
    p0, p1, p2 = T(bx, by, d), T(bx + dx * length, by + dy * length, d), T(bx + dx * (length + 30), by + dy * (length + 30), d)
    for me, h, a0, a1, r in ((PRISM, side_col, p0, p1, .15), (TIP, '#ffa6dc', p1, p2, .15)):
        v = a1 - a0
        obj(me, h, (a0 + a1) / 2, (r, r, v.length), v.to_track_quat('Z', 'Y'), rough=.12)

def hand(T, shoulder, hnd, big):
    (sx, sy), (hx, hy) = shoulder, hnd
    side = -1 if sx < 200 else 1
    mid = ((sx + hx) / 2 + side * 22, (sy + hy) / 2 + 10)
    lift = 70 + 60 * max(0, min(1, (300 - hy) / 90))   # wysoko uniesiona łapka wychodzi przed głowę
    tube([T(sx, sy, 20), T(*mid, lift), T(hx, hy, lift + 25)], '#f884cb', [.15, .13, .13])
    T.ball(hx, hy, lift + 25, 18 + 13 * big, 17 + 9 * big, 15 + 6 * big, '#f884cb')
    for dx in (-12, 0, 12): T.ball(hx + dx, hy - 13 - 2 * big + abs(dx) * .25, lift + 27, 6 + 3 * big, 7 + 3 * big, 6 + 2 * big, '#f884cb')

def on_head(x, y, extra=2):
    k = 1 - ((x - 200) / 128) ** 2 - ((y - 175) / 102) ** 2
    return 80 * math.sqrt(max(k, .02)) + extra

def line(T, pts, r, h=rig.INK):
    tube([T(x, y, on_head(x, y, 4)) for x, y in pts], h, [r / 100] * len(pts))

def quad(p0, c, p1, n=5):
    return [((1-t)**2*p0[0] + 2*(1-t)*t*c[0] + t*t*p1[0], (1-t)**2*p0[1] + 2*(1-t)*t*c[1] + t*t*p1[1]) for t in (i/(n-1) for i in range(n))]

def build_front(p):
    B, H = Xf(p), Xf(p, head=True)
    fl, fr = p['feet']
    a = math.radians(p['tail'])
    tail = [rotp(x, y, p['tail'], 240, 340) for x, y in ((225, 335), (300, 362), (352, 325), (354, 262))]
    tube([B(x, y, d) for (x, y), d in zip(tail, (-30, -35, -30, -25))], '#f257cf', [.30, .25, .15, .03])
    B.ball(200, 300, 0, 68, 62, 55, '#ff9fd6')
    B.ball(200, 314, 40, 41, 40, 20, '#ffd3ea', rough=.4)
    B.ball(160, 354 + fl, 35, 31, 17, 30, '#f884cb'); B.ball(240, 354 + fr, 35, 31, 17, 30, '#f884cb')
    H.ball(200, 175, 0, 128, 102, 80, '#ff9fd6')
    for i, (bx, by) in enumerate(rig.GILL_BASE):
        d = -1 if i < 3 else 1
        ang = [220, 197, 166, -40, -17, 14][i] + d * p['gill'] * (1 + .3 * (i % 3 - 1))
        crystal(H, bx, by, ang, -18, 46, ['#8e3fc4', '#d446c6', '#4e319c'][i % 3])
    lx, ly = p['look']
    for i, x in enumerate((146, 254)):
        k = p['eyes']
        if k == 'peek': k = 'closed' if i == 0 else 'wide'
        if k in ('closed', 'blink'): line(H, quad((x - 16, 172), (x, 186), (x + 16, 172)), 3.6)
        elif k == 'happy': line(H, quad((x - 16, 179), (x, 156), (x + 16, 179)), 4)
        else:
            r = 22 if k == 'wide' else 18
            ex, ey = x + lx, 172 + ly; d = on_head(ex, ey, -5)
            H.ball(ex, ey, d, r, r, 12, '#241a5a', rough=.05)
            H.ball(ex + 6, ey - 6, d + 12, r * .3, r * .3, 3, '#ffffff')
            if k == 'half': line(H, [(x - 20, 168), (x, 168), (x + 20, 168)], 7, '#e88cc4')
            if k == 'sad': line(H, [(x - 18, 148 if i == 0 else 136), (x + 18, 136 if i == 0 else 148)], 3)
    for x in (122, 278): H.ball(x, 206, on_head(x, 206, -6), 18, 11, 7, '#f257cf', rough=.6)
    m = p['mouth']
    if m == 'smile': line(H, quad((176, 197), (200, 224), (224, 197)), 3.4)
    elif m == 'flat': line(H, [(184, 207), (200, 207), (216, 207)], 3.4)
    elif m == 'sad': line(H, quad((180, 217), (200, 196), (220, 217)), 3.4)
    else:
        rx, ry = dict(big=(27, 19), o=(10, 13), yawn=(21, 27))[m]
        cy = 212 if m != 'yawn' else 217
        H.ball(200, cy, on_head(200, cy, -5), rx, ry, 9, '#241a5a')
        if m != 'o': H.ball(200, cy + ry * .5, on_head(200, cy, 1), rx * .55, ry * .4, 6, '#ff7fb8')
    big = p.get('bighands', 0.0)
    hand(B, rig.SHOULDER_L, p['hl'], big); hand(B, rig.SHOULDER_R, p['hr'], big)

def build_side(w):
    ph = w['phase'] * 2 * math.pi
    step = math.sin(ph) * 17 if w['phase'] else 0
    def S(x, y, d=0.0, lean=True):
        if lean: x, y = rotp(x, y, w['lean'], 0, 350)
        return V(w['x'] + w['face'] * x, y + w['bob'], d)
    def ball(x, y, d, rx, rz, ry, h, rough=.28, lean=True):
        obj(SPHERE, h, S(x, y, d, lean), (rx / 100, ry / 100, rz / 100), rough=rough)
    tube([S(x, y, d) for x, y, d in ((-20, 310, 0), (-70, 330, 0), (-115, 300, 5), (-104, 246, 10))], '#f257cf', [.28, .22, .14, .03])
    ball(-4 - step, 357 - max(0, -step) * .5, -30, 24, 13, 20, '#e873bb', lean=False)
    ball(0, 304, 0, 44, 54, 48, '#ff9fd6'); ball(20, 312, 32, 22, 34, 18, '#ffd3ea')
    ball(10, 214, 0, 68, 60, 62, '#ff9fd6')
    for i, (bx, by, ang) in enumerate([(-32, 172, 194), (-40, 205, 176), (-30, 236, 156)]):
        a = math.radians(ang + (6 * math.sin(ph * 2) if w['phase'] else 0))
        for depth, col in ((34, ['#8e3fc4', '#d446c6', '#4e319c'][i]), (-34, '#4e319c')):
            p0 = S(bx, by, depth); p1 = S(bx + math.cos(a) * 44, by + math.sin(a) * 44, depth); p2 = S(bx + math.cos(a) * 70, by + math.sin(a) * 70, depth)
            for me, h, a0, a1 in ((PRISM, col, p0, p1), (TIP, '#ffa6dc', p1, p2)):
                v = a1 - a0; obj(me, h, (a0 + a1) / 2, (.12, .12, v.length), v.to_track_quat('Z', 'Y'), rough=.12)
    ball(36, 232, 55, 13, 8, 5, '#f257cf', .6)
    if w['happy']: tube([S(x, y, 62) for x, y in quad((34, 208), (46, 190), (58, 208))], rig.INK, [.035] * 5)
    else: ball(46, 206, 54, 12, 12, 9, '#241a5a', .05); ball(50, 202, 63, 4, 4, 2, '#ffffff')
    tube([S(x, y, 60) for x, y in quad((52, 238), (64, 247), (74, 232))], rig.INK, [.025] * 5)
    hnd = (46 + 36 * w['reach'], 292 - 26 * w['reach']) if (w['carry'] or w['reach'] > 0) else (14 - step * 1.3, 326)
    if w['happy']: hnd = (62, 228)
    tube([S(10, 282, 40), S((10 + hnd[0]) / 2, (282 + hnd[1]) / 2 + 16, 62), S(*hnd, 66)], '#f884cb', [.13, .11, .11])
    ball(hnd[0], hnd[1], 66, 15, 14, 12, '#f884cb')
    ball(6 + step, 358 - max(0, step) * .5, 30, 26, 14, 22, '#f884cb', lean=False)

for name in names:
    ts, _ = rig.frames(name)
    os.makedirs(f'{OUT}/{name}', exist_ok=True)
    for i, t in enumerate(ts):
        p = rig.pose(name, t)
        (build_side if name == 'fetch' else build_front)(p)
        sc.render.filepath = f'{OUT}/{name}/{i:03}.png'
        bpy.ops.render.render(write_still=True)
        for o in temp:
            data = o.data
            bpy.data.objects.remove(o)
            if isinstance(data, bpy.types.Curve): bpy.data.curves.remove(data)
        temp.clear()
    print('GOTOWE', name, len(ts), flush=True)
