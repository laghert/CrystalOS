//! Aksel jako prosta bryła 3D (motyw XP): mało ścianek, płaskie cieniowanie, liczone na żywo.

use crate::zywy::{Frame, Mood};
use gtk::prelude::*;
use gtk::{gdk, glib, graphene};
use std::f32::consts::{PI, TAU};

const SIZE: usize = 360;
/// Lewy górny róg i bok obrazu we współrzędnych rysunku 400×400.
const ORIGIN: (f32, f32) = (-20.0, -30.0);
const SPAN: f32 = 440.0;

pub fn area() -> graphene::Rect {
    graphene::Rect::new(ORIGIN.0, ORIGIN.1, SPAN, SPAN)
}

#[derive(Clone, Copy)]
struct V(f32, f32, f32);

impl V {
    fn sub(self, o: V) -> V {
        V(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
    fn add(self, o: V) -> V {
        V(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
    fn mul(self, k: f32) -> V {
        V(self.0 * k, self.1 * k, self.2 * k)
    }
    fn cross(self, o: V) -> V {
        V(self.1 * o.2 - self.2 * o.1, self.2 * o.0 - self.0 * o.2, self.0 * o.1 - self.1 * o.0)
    }
    fn dot(self, o: V) -> f32 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    fn unit(self) -> V {
        let len = self.dot(self).sqrt().max(1e-6);
        self.mul(1.0 / len)
    }
}

/// Obrót głowy wokół punktu pod brodą: kiwanie (z) i rozglądanie (y).
#[derive(Clone, Copy)]
struct Turn {
    pivot: V,
    roll: f32,
    yaw: f32,
}

impl Turn {
    const NONE: Turn = Turn { pivot: V(0.0, 0.0, 0.0), roll: 0.0, yaw: 0.0 };

    fn apply(&self, p: V) -> V {
        let q = p.sub(self.pivot);
        let (s, c) = self.yaw.sin_cos();
        let q = V(q.0 * c + q.2 * s, q.1, -q.0 * s + q.2 * c);
        let (s, c) = self.roll.sin_cos();
        V(q.0 * c - q.1 * s, q.0 * s + q.1 * c, q.2).add(self.pivot)
    }
}

/// Płótno z buforem głębi. Współrzędne sceny: x w prawo, y w dół (jak rysunek), z do widza.
struct Canvas {
    pixels: Vec<u8>,
    depth: Vec<f32>,
}

impl Canvas {
    fn new() -> Canvas {
        Canvas { pixels: vec![0; SIZE * SIZE * 4], depth: vec![f32::MIN; SIZE * SIZE] }
    }

    fn project(p: V) -> V {
        let near = 1400.0 / (1400.0 - p.2);
        let k = SIZE as f32 / SPAN;
        V(((p.0 - 200.0) * near + 200.0 - ORIGIN.0) * k, ((p.1 - 220.0) * near + 220.0 - ORIGIN.1) * k, p.2)
    }

    fn triangle(&mut self, a: V, b: V, c: V, colour: [f32; 3], gloss: f32) {
        let mut normal = b.sub(a).cross(c.sub(a)).unit();
        if normal.2 < 0.0 {
            normal = normal.mul(-1.0);
        }
        self.smooth([a, b, c], [normal; 3], colour, gloss);
    }

    /// Trójkąt z osobną normalną w każdym rogu, więc ścianki nie mają ostrych krawędzi.
    fn smooth(&mut self, [a, b, c]: [V; 3], normals: [V; 3], colour: [f32; 3], gloss: f32) {
        let light = V(-0.45, -0.65, 0.62).unit();
        let half = light.add(V(0.0, 0.0, 1.0)).unit();
        let lit = |n: V| {
            let diffuse = n.dot(light).max(0.0);
            let shine = n.dot(half).max(0.0).powi(40) * gloss;
            // Jaśniejsza obwódka od tyłu odcina postać od tła.
            let rim = (1.0 - n.2.abs()).powi(3) * 0.28;
            [0.58 + 0.50 * diffuse, shine + rim]
        };
        let shades = normals.map(lit);

        let (a, b, c) = (Self::project(a), Self::project(b), Self::project(c));
        let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        if area.abs() < 1e-3 {
            return;
        }
        let min_x = a.0.min(b.0).min(c.0).floor().max(0.0) as usize;
        let max_x = (a.0.max(b.0).max(c.0).ceil().max(0.0) as usize).min(SIZE - 1);
        let min_y = a.1.min(b.1).min(c.1).floor().max(0.0) as usize;
        let max_y = (a.1.max(b.1).max(c.1).ceil().max(0.0) as usize).min(SIZE - 1);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let w0 = ((b.0 - px) * (c.1 - py) - (b.1 - py) * (c.0 - px)) / area;
                let w1 = ((c.0 - px) * (a.1 - py) - (c.1 - py) * (a.0 - px)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -0.001 || w1 < -0.001 || w2 < -0.001 {
                    continue;
                }
                let z = w0 * a.2 + w1 * b.2 + w2 * c.2;
                let at = y * SIZE + x;
                if z > self.depth[at] {
                    self.depth[at] = z;
                    let k = w0 * shades[0][0] + w1 * shades[1][0] + w2 * shades[2][0];
                    let add = w0 * shades[0][1] + w1 * shades[1][1] + w2 * shades[2][1];
                    let rgb: [u8; 3] = std::array::from_fn(|i| ((colour[i] * k + add) * 255.0).clamp(0.0, 255.0) as u8);
                    self.pixels[at * 4..at * 4 + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                }
            }
        }
    }

    /// Elipsoida z niewielu ścianek.
    fn ball(&mut self, centre: V, radii: V, colour: [f32; 3], gloss: f32, turn: Turn) {
        const RINGS: usize = 14;
        const SIDES: usize = 22;
        let at = |i: usize, j: usize| {
            let (lat, lon) = (PI * i as f32 / RINGS as f32, TAU * j as f32 / SIDES as f32);
            turn.apply(centre.add(V(radii.0 * lat.sin() * lon.cos(), -radii.1 * lat.cos(), radii.2 * lat.sin() * lon.sin())))
        };
        // Normalna elipsoidy: kierunek od środka podzielony przez kwadraty promieni.
        let normal = |p: V| {
            let q = p.sub(turn.apply(centre));
            let local = Turn { pivot: V(0.0, 0.0, 0.0), roll: -turn.roll, yaw: 0.0 }.apply(q);
            let n = V(local.0 / (radii.0 * radii.0), local.1 / (radii.1 * radii.1), local.2 / (radii.2 * radii.2)).unit();
            Turn { pivot: V(0.0, 0.0, 0.0), roll: turn.roll, yaw: 0.0 }.apply(n)
        };
        for i in 0..RINGS {
            for j in 0..SIDES {
                let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                if i + 1 < RINGS {
                    self.smooth([a, b, c], [normal(a), normal(b), normal(c)], colour, gloss);
                }
                if i > 0 {
                    self.smooth([a, c, d], [normal(a), normal(c), normal(d)], colour, gloss);
                }
            }
        }
    }

    /// Graniastosłup zakończony ostrzem: skrzele-kryształ.
    fn spike(&mut self, base: V, tip: V, width: f32, colour: [f32; 3], point: [f32; 3], turn: Turn) {
        let axis = tip.sub(base).unit();
        let side = axis.cross(V(0.0, 0.0, 1.0)).unit();
        let up = axis.cross(side).unit();
        let neck = base.add(tip.sub(base).mul(0.62));
        let ring = |centre: V, w: f32| {
            let corner: [V; 5] = std::array::from_fn(|i| {
                let a = TAU * i as f32 / 5.0;
                turn.apply(centre.add(side.mul(a.cos() * w)).add(up.mul(a.sin() * w)))
            });
            corner
        };
        let (low, mid) = (ring(base, width * 0.8), ring(neck, width));
        for i in 0..5 {
            let j = (i + 1) % 5;
            self.triangle(low[i], mid[i], mid[j], colour, 0.7);
            self.triangle(low[i], mid[j], low[j], colour, 0.7);
            self.triangle(mid[i], turn.apply(tip), mid[j], point, 0.9);
        }
    }

    /// Ramię jako łańcuszek kul od barku do łapki.
    fn limb(&mut self, from: V, to: V, radius: f32, colour: [f32; 3]) {
        for i in 0..=6 {
            let k = i as f32 / 6.0;
            let mut p = from.add(to.sub(from).mul(k));
            p.2 += (k * PI).sin() * 26.0;
            self.ball(p, V(radius, radius, radius), colour, 0.25, Turn::NONE);
        }
    }
}

const SKIN: [f32; 3] = [1.0, 0.62, 0.83];
const BELLY: [f32; 3] = [1.0, 0.85, 0.93];
const DEEP: [f32; 3] = [0.95, 0.42, 0.75];
const INK: [f32; 3] = [0.17, 0.12, 0.36];
const PURPLE: [f32; 3] = [0.56, 0.25, 0.77];
const TIP: [f32; 3] = [1.0, 0.56, 0.82];

pub fn render(f: &Frame) -> gdk::Texture {
    let p = f.pose;
    let mut c = Canvas::new();
    let (breath, hop) = (f.breath(), f.hop());
    let y = |v: f32| v + hop;
    let head = Turn {
        pivot: V(200.0, y(268.0), 0.0),
        roll: (p.tilt + (f.t * 0.9).sin() * 1.2).to_radians(),
        yaw: f.look.0 * 0.022 + (f.t * 0.6).sin() * 0.10,
    };

    // Ogon
    let wag = (f.t * if f.mood == Mood::Happy { 9.0 } else { 2.1 }).sin() * 14.0;
    for i in 0..9 {
        let k = i as f32 / 8.0;
        let at = V(235.0 + k * 120.0 + wag * k, y(345.0 - k * k * 85.0), -30.0 - 20.0 * k);
        let r = 30.0 * (1.0 - k) + 7.0;
        c.ball(at, V(r, r, r * 0.6), DEEP, 0.3, Turn::NONE);
    }
    c.ball(V(200.0, y(300.0), 0.0), V(68.0 - breath, 62.0 + breath, 56.0), SKIN, 0.35, Turn::NONE);
    c.ball(V(200.0, y(314.0), 34.0), V(42.0, 40.0, 30.0), BELLY, 0.3, Turn::NONE);
    for x in [160.0, 240.0] {
        c.ball(V(x, y(355.0), 34.0), V(31.0, 17.0, 36.0), DEEP, 0.3, Turn::NONE);
    }

    let lift = breath * 2.5;
    let swing = (f.t * 3.1).sin() * 3.5 + hop * 0.25;
    for (i, (bx, by, angle)) in [(108.0, 130.0, 222.0_f32), (94.0, 168.0, 197.0), (100.0, 206.0, 166.0)].into_iter().enumerate() {
        let d = swing * (1.0 + i as f32 * 0.35) - p.frown * 14.0;
        for (x, a) in [(bx, angle - d), (400.0 - bx, 180.0 - angle + d)] {
            let (s, co) = a.to_radians().sin_cos();
            let base = V(x, y(by + lift), -12.0);
            c.spike(base, base.add(V(co * 84.0, s * 84.0, -6.0)), 15.0, PURPLE, TIP, head);
        }
    }
    c.ball(V(200.0, y(175.0 + lift), 0.0), V(128.0, 102.0, 84.0), SKIN, 0.45, head);

    let (lx, ly) = f.look;
    for (x, shut) in [(146.0, p.shut.0.max(f.blink())), (254.0, p.shut.1.max(f.blink()))] {
        let eye = y(172.0 + lift);
        if p.happy > 0.5 || shut > 0.6 {
            let bow = if p.happy > 0.5 { -1.0 } else { 0.8 };
            for i in -3..=3 {
                let k = i as f32 / 3.0;
                c.ball(V(x + k * 18.0, eye + bow * (10.0 - 14.0 * k * k), 79.0 - k * k * 5.0), V(4.5, 4.5, 4.5), INK, 0.1, head);
            }
        } else {
            let open = (1.0 - shut).max(0.15);
            c.ball(V(x + lx, eye + ly, 74.0), V(19.0, 20.0 * open, 12.0), INK, 0.9, head);
            c.ball(V(x + lx + 6.0, eye + ly - 7.0 * open, 86.0), V(5.5, 5.5 * open, 3.0), [1.0; 3], 0.0, head);
        }
        if p.frown > 0.4 {
            let inner = if x < 200.0 { 1.0 } else { -1.0 };
            for i in 0..5 {
                let k = i as f32 / 4.0 - 0.5;
                c.ball(V(x + k * 32.0 * inner, eye - 32.0 - k * 12.0, 76.0), V(4.0, 4.0, 4.0), INK, 0.0, head);
            }
        }
    }
    for x in [118.0, 282.0] {
        c.ball(V(x, y(208.0 + lift), 63.0), V(18.0, 11.0, 8.0), DEEP, 0.2, head);
    }
    let mouth = y(209.0 + lift);
    if p.open_mouth > 0.25 {
        let o = p.open_mouth;
        c.ball(V(200.0, mouth + 6.0 * o, 73.0), V(24.0 * o, 20.0 * o, 12.0), INK, 0.0, head);
        c.ball(V(200.0, mouth + 16.0 * o, 82.0), V(13.0 * o, 7.0 * o, 5.0), DEEP, 0.2, head);
    } else {
        for i in -4..=4 {
            let k = i as f32 / 4.0;
            let bend = (1.0 - k * k) * (10.0 - 18.0 * p.frown) - 2.0;
            c.ball(V(200.0 + k * 24.0, mouth + bend, 81.0 - k * k * 4.0), V(3.8, 3.8, 3.8), INK, 0.0, head);
        }
    }
    if f.mood == Mood::Serious {
        for cx in [146.0, 254.0] {
            for i in 0..26 {
                let a = TAU * i as f32 / 26.0;
                c.ball(V(cx + a.cos() * 32.0, y(172.0 + lift) + a.sin() * 26.0, 90.0), V(3.5, 3.5, 3.5), INK, 0.3, head);
            }
        }
    }

    // Z legitymacją łapki rysuje się płasko na niej.
    if p.card <= 0.5 {
        let big = p.big_hands;
        let front = if big > 0.5 { 100.0 } else { 58.0 };
        for (sx, (hx, hy)) in [(158.0, p.left), (242.0, p.right)] {
            let hand = V(hx, y(hy), front);
            c.limb(V(sx, y(278.0), 20.0), hand, 14.0, DEEP);
            c.ball(hand, V(18.0 + 14.0 * big, 17.0 + 11.0 * big, 16.0), SKIN, 0.4, Turn::NONE);
            for dx in [-12.0, 0.0, 12.0] {
                c.ball(hand.add(V(dx * (1.0 + big * 0.5), -13.0 - 6.0 * big + f32::abs(dx) * 0.25, 2.0)), V(6.0 + 4.0 * big, 7.0 + 5.0 * big, 6.0), SKIN, 0.3, Turn::NONE);
            }
        }
    }
    gdk::MemoryTexture::new(SIZE as i32, SIZE as i32, gdk::MemoryFormat::R8g8b8a8, &glib::Bytes::from_owned(c.pixels), SIZE * 4).upcast()
}
