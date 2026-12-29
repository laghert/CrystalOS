//! Aksel rysowany na żywo. Poza dochodzi do celu płynnie, więc zmiany nastroju się przenikają,
//! a wszystko chodzi w rytmie odświeżania monitora i jest ostre w każdym rozmiarze.
//! Trzy sposoby rysowania dzielą jedną pozę i te same rekwizyty: gładki, pikselowy i 3D.

use crate::i18n::tr;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, pango};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mood {
    #[default]
    Idle,
    Wave,
    Listen,
    Card,
    Cover,
    Peek,
    Weak,
    Strong,
    Happy,
    Think,
    Measure,
    Serious,
    Fetch,
    Wait,
    Tower,
    Error,
    Sleep,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Style {
    #[default]
    Smooth,
    Pixel,
    Solid,
}

/// To, co płynnie się zmienia. Współrzędne jak w rysunku Aksela (400×400).
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub left: (f32, f32),
    pub right: (f32, f32),
    /// Jak wysoko trzymana legitymacja (0 = schowana).
    pub card: f32,
    /// Zamknięcie lewego i prawego oka (0 otwarte, 1 zamknięte).
    pub shut: (f32, f32),
    pub happy: f32,
    pub open_mouth: f32,
    pub frown: f32,
    pub tilt: f32,
    pub big_hands: f32,
    /// Widoczność rekwizytu bieżącego nastroju.
    pub prop: f32,
}

const REST: Pose = Pose { left: (124.0, 318.0), right: (276.0, 318.0), card: 0.0, shut: (0.0, 0.0), happy: 0.0, open_mouth: 0.0, frown: 0.0, tilt: 0.0, big_hands: 0.0, prop: 1.0 };

/// Poza, do której Aksel dąży w chwili `t`; część nastrojów rusza się w czasie.
pub fn target(mood: Mood, t: f32) -> Pose {
    match mood {
        Mood::Idle => REST,
        Mood::Wave => Pose { right: (322.0 + (t * 9.0).sin() * 24.0, 196.0 + (t * 9.0).cos().abs() * 8.0), open_mouth: 0.55, tilt: -4.0, ..REST },
        Mood::Listen => Pose { left: (76.0, 188.0), tilt: -10.0, open_mouth: 0.15, ..REST },
        Mood::Card => Pose { left: (92.0, 322.0), right: (308.0, 322.0), card: 1.0, ..REST },
        Mood::Cover => Pose { left: (150.0, 176.0), right: (250.0, 176.0), shut: (1.0, 1.0), big_hands: 1.0, ..REST },
        Mood::Peek => Pose { left: (150.0, 176.0), right: (292.0, 226.0), shut: (1.0, 0.0), big_hands: 1.0, open_mouth: 0.35, tilt: -6.0, ..REST },
        Mood::Weak => Pose { right: (292.0, 290.0), frown: 1.0, tilt: 7.0, ..REST },
        Mood::Strong => Pose { left: (102.0, 214.0), right: (298.0, 214.0), happy: 1.0, open_mouth: 1.0, ..REST },
        Mood::Happy => Pose { left: (104.0, 236.0 + (t * 7.0).sin() * 22.0), right: (296.0, 236.0 - (t * 7.0).sin() * 22.0), happy: 1.0, open_mouth: 0.8, ..REST },
        Mood::Think => Pose { right: (232.0, 258.0), left: (140.0, 312.0), tilt: 9.0, ..REST },
        Mood::Measure => {
            let reach = 30.0 + (t * 1.9).sin() * 26.0;
            Pose { left: (106.0 - reach, 290.0), right: (294.0 + reach, 290.0), open_mouth: 0.2, ..REST }
        }
        Mood::Serious => Pose { left: (168.0, 320.0), right: (232.0, 320.0), frown: 0.25, ..REST },
        Mood::Fetch => Pose { left: (140.0, 312.0 + (t * 6.0).sin() * 4.0), right: (260.0, 312.0 + (t * 6.0).sin() * 4.0), open_mouth: 0.35, ..REST },
        Mood::Wait => Pose { right: (306.0, 280.0), shut: (0.45, 0.45), tilt: (t * 0.9).sin() * 6.0, ..REST },
        Mood::Tower => Pose { left: (98.0, 286.0 - ((t * 1.4).fract() * TAU / 2.0).sin() * 66.0), right: (286.0, 312.0), open_mouth: 0.5, tilt: -5.0, ..REST },
        Mood::Error => Pose { left: (96.0, 226.0), right: (304.0, 226.0), frown: 1.0, tilt: -8.0, ..REST },
        Mood::Sleep => Pose { left: (150.0, 330.0), right: (250.0, 330.0), shut: (1.0, 1.0), tilt: 13.0, ..REST },
    }
}

/// Krok w stronę celu niezależny od liczby klatek.
pub fn ease(from: f32, to: f32, dt: f32) -> f32 {
    from + (to - from) * (1.0 - (-dt * 13.0).exp())
}

pub fn step(p: &mut Pose, goal: &Pose, dt: f32) {
    for (a, b) in [
        (&mut p.left.0, goal.left.0), (&mut p.left.1, goal.left.1), (&mut p.right.0, goal.right.0), (&mut p.right.1, goal.right.1),
        (&mut p.card, goal.card), (&mut p.shut.0, goal.shut.0), (&mut p.shut.1, goal.shut.1), (&mut p.happy, goal.happy),
        (&mut p.open_mouth, goal.open_mouth), (&mut p.frown, goal.frown), (&mut p.tilt, goal.tilt), (&mut p.big_hands, goal.big_hands),
        (&mut p.prop, goal.prop),
    ] {
        *a = ease(*a, b, dt);
    }
}

/// Wszystko, czego potrzeba do narysowania jednej klatki.
pub struct Frame {
    pub t: f32,
    pub pose: Pose,
    pub mood: Mood,
    /// Czas od ostatniej zmiany nastroju.
    pub age: f32,
    pub look: (f32, f32),
}

impl Frame {
    pub fn breath(&self) -> f32 {
        (self.t * TAU / if self.mood == Mood::Sleep { 5.0 } else { 3.2 }).sin()
    }

    /// Sprężysty podskok po radosnej zmianie.
    pub fn hop(&self) -> f32 {
        if matches!(self.mood, Mood::Strong | Mood::Happy | Mood::Wave) && self.age < 1.6 {
            -(self.age * 7.0).sin().abs() * 34.0 * (1.0 - self.age / 1.6)
        } else {
            0.0
        }
    }

    pub fn blink(&self) -> f32 {
        if (self.t % 4.3) > 4.14 { 1.0 } else { 0.0 }
    }
}

mod imp {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    pub struct Zywy {
        pub mood: Cell<Mood>,
        pub style: Cell<Style>,
        pub size: Cell<(i32, i32)>,
        pub pose: Cell<Option<Pose>>,
        pub last: Cell<i64>,
        pub time: Cell<f32>,
        /// Kiedy ostatnio zmienił się nastrój (do podskoku i drzemki).
        pub since: Cell<f32>,
        /// Kiedy ostatnio ktoś coś robił.
        pub active: Cell<f32>,
        pub look: Cell<(f32, f32)>,
        pub look_goal: Cell<Option<f32>>,
        pub name: RefCell<String>,
        pub login: RefCell<String>,
        pub font: RefCell<Option<String>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Zywy {
        const NAME: &'static str = "CrystalAkselZywy";
        type Type = super::Zywy;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Zywy {}

    impl WidgetImpl for Zywy {
        fn measure(&self, o: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            let (w, h) = self.size.get();
            let v = if o == gtk::Orientation::Horizontal { w } else { h };
            (v, v, -1, -1)
        }

        fn snapshot(&self, s: &gtk::Snapshot) {
            let widget = self.obj();
            let (w, h) = (widget.width() as f32, widget.height() as f32);
            let k = (w / 430.0).min(h / 400.0);
            if k <= 0.0 {
                return;
            }
            let origin = graphene::Point::new((w - 400.0 * k) / 2.0, h - 385.0 * k);
            let frame = widget.frame();
            match self.style.get() {
                Style::Smooth => {
                    s.save();
                    s.translate(&origin);
                    s.scale(k, k);
                    draw(&widget, s, &frame, true);
                    s.restore();
                }
                Style::Pixel => pixelated(&widget, s, &frame, w, h),
                Style::Solid => {
                    s.save();
                    s.translate(&origin);
                    s.scale(k, k);
                    solid(&widget, s, &frame);
                    s.restore();
                }
            }
        }
    }
}

/// Rysunek w małej rozdzielczości, powiększony bez wygładzania.
fn pixelated(widget: &Zywy, s: &gtk::Snapshot, frame: &Frame, w: f32, h: f32) {
    let Some(renderer) = widget.native().and_then(|n| n.renderer()) else { return };
    let small = gtk::Snapshot::new();
    let k = 112.0 / 430.0;
    small.save();
    small.scale(k, k);
    small.translate(&graphene::Point::new(15.0, 15.0));
    draw(widget, &small, frame, false);
    small.restore();
    let Some(node) = small.to_node() else { return };
    let view = graphene::Rect::new(0.0, 0.0, 112.0, 104.0);
    let texture = renderer.render_texture(node, Some(&view));
    let k = (w / 112.0).min(h / 104.0);
    let target = graphene::Rect::new((w - 112.0 * k) / 2.0, h - 104.0 * k, 112.0 * k, 104.0 * k);
    s.append_scaled_texture(&texture, gsk::ScalingFilter::Nearest, &target);
    // Legitymacja ostro na wierzchu: po pikselizacji napisu nie dałoby się przeczytać.
    if frame.pose.card > 0.02 {
        let k = (w / 430.0).min(h / 400.0);
        s.save();
        s.translate(&graphene::Point::new((w - 400.0 * k) / 2.0, h - 385.0 * k));
        s.scale(k, k);
        card(widget, s, frame);
        paws(s, &frame.pose);
        s.restore();
    }
}

fn solid(widget: &Zywy, s: &gtk::Snapshot, frame: &Frame) {
    oval(s, 200.0, 372.0, 105.0, 12.0, "rgba(0,0,0,0.35)");
    props_back(s, frame);
    s.append_scaled_texture(&crate::bryla::render(frame), gsk::ScalingFilter::Linear, &crate::bryla::area());
    if frame.pose.card > 0.02 {
        card(widget, s, frame);
        paws(s, &frame.pose);
    }
    props_front(widget, s, frame);
}

fn c(hex: &str) -> gdk::RGBA {
    gdk::RGBA::parse(hex).expect("stały kolor")
}
const INK: &str = "#2e2468";
const LIMB: &str = "#f884cb";

fn fill(s: &gtk::Snapshot, path: &gsk::Path, colour: &str) {
    s.append_fill(path, gsk::FillRule::Winding, &c(colour));
}

fn stroke(s: &gtk::Snapshot, path: &gsk::Path, width: f32, colour: &str) {
    let pen = gsk::Stroke::new(width);
    pen.set_line_cap(gsk::LineCap::Round);
    pen.set_line_join(gsk::LineJoin::Round);
    s.append_stroke(path, &pen, &c(colour));
}

fn svg(data: &str) -> gsk::Path {
    gsk::Path::parse(data).expect("stała ścieżka")
}

fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> gsk::Path {
    // Cztery łuki Béziera.
    const K: f32 = 0.5523;
    let b = gsk::PathBuilder::new();
    b.move_to(cx + rx, cy);
    b.cubic_to(cx + rx, cy + ry * K, cx + rx * K, cy + ry, cx, cy + ry);
    b.cubic_to(cx - rx * K, cy + ry, cx - rx, cy + ry * K, cx - rx, cy);
    b.cubic_to(cx - rx, cy - ry * K, cx - rx * K, cy - ry, cx, cy - ry);
    b.cubic_to(cx + rx * K, cy - ry, cx + rx, cy - ry * K, cx + rx, cy);
    b.close();
    b.to_path()
}

fn oval(s: &gtk::Snapshot, cx: f32, cy: f32, rx: f32, ry: f32, colour: &str) {
    fill(s, &ellipse(cx, cy, rx, ry), colour);
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> gsk::Path {
    let b = gsk::PathBuilder::new();
    b.add_rounded_rect(&gsk::RoundedRect::from_rect(graphene::Rect::new(x, y, w, h), r));
    b.to_path()
}

/// Miękko cieniowana bryła: jaśniej u góry z lewej.
fn blob(s: &gtk::Snapshot, cx: f32, cy: f32, rx: f32, ry: f32, light: &str, dark: &str) {
    let path = ellipse(cx, cy, rx, ry);
    s.push_fill(&path, gsk::FillRule::Winding);
    s.append_radial_gradient(
        &graphene::Rect::new(cx - rx, cy - ry, rx * 2.0, ry * 2.0),
        &graphene::Point::new(cx - rx * 0.35, cy - ry * 0.45),
        rx * 1.7,
        ry * 1.7,
        0.0,
        1.0,
        &[gsk::ColorStop::new(0.0, c(light)), gsk::ColorStop::new(1.0, c(dark))],
    );
    s.pop();
}

/// Skrzele-kryształ: trzy pasy trzonu i trzy ścianki czubka.
fn gill(s: &gtk::Snapshot, x: f32, y: f32, angle: f32, long: f32, glow: f32) {
    s.save();
    s.translate(&graphene::Point::new(x, y));
    s.rotate(angle);
    for (top, bottom, colour) in [(-15.0, -5.0, "#d446c6"), (-5.0, 6.0, "#8e3fc4"), (6.0, 15.0, "#4e319c")] {
        fill(s, &svg(&format!("M0 {top}L{long} {0}L{long} {1}L0 {bottom}Z", top * 0.86, bottom * 0.86)), colour);
    }
    let tip = long + 32.0;
    for (data, colour) in [
        (format!("M{long} -13L{tip} 0L{long} -4Z"), "#ff8fd0"),
        (format!("M{long} -4L{tip} 0L{long} 5Z"), "#ffc7e8"),
        (format!("M{long} 5L{tip} 0L{long} 13Z"), "#f257cf"),
    ] {
        fill(s, &svg(&data), colour);
    }
    if glow > 0.02 {
        s.push_opacity(f64::from(glow));
        oval(s, tip, 0.0, 6.0, 6.0, "#ffffff");
        s.pop();
    }
    s.restore();
}

fn sparkle(s: &gtk::Snapshot, x: f32, y: f32, r: f32, colour: &str) {
    fill(s, &svg(&format!("M{x} {}Q{x} {y} {} {y}Q{x} {y} {x} {}Q{x} {y} {} {y}Q{x} {y} {x} {}Z", y - r, x + r, y + r, x - r, y - r)), colour);
}

#[allow(clippy::too_many_arguments)] // jedno miejsce rysowania tekstu
fn text(widget: &Zywy, s: &gtk::Snapshot, value: &str, x: f32, y: f32, size: f32, weight: pango::Weight, width: f32, colour: &str) {
    let layout = widget.create_pango_layout(Some(value));
    let mut font = pango::FontDescription::new();
    if let Some(family) = widget.imp().font.borrow().as_deref() {
        font.set_family(family);
    }
    font.set_weight(weight);
    font.set_absolute_size(f64::from(size * pango::SCALE as f32));
    layout.set_font_description(Some(&font));
    layout.set_width((width * pango::SCALE as f32) as i32);
    layout.set_ellipsize(pango::EllipsizeMode::End);
    s.save();
    s.translate(&graphene::Point::new(x, y));
    s.append_layout(&layout, &c(colour));
    s.restore();
}

// Łapki zawsze wyrastają z barków, więc nie mogą się odczepić.
fn arms(s: &gtk::Snapshot, p: &Pose) {
    for (sx, (hx, hy), side) in [(158.0, p.left, -1.0), (242.0, p.right, 1.0)] {
        let path = svg(&format!("M{sx} 278Q{} {} {hx} {hy}", (sx + hx) / 2.0 + side * 22.0, (278.0 + hy) / 2.0 + 10.0));
        stroke(s, &path, 33.0, "#e873bb");
        stroke(s, &path, 27.0, LIMB);
    }
}

fn paws(s: &gtk::Snapshot, p: &Pose) {
    let big = p.big_hands;
    for (hx, hy) in [p.left, p.right] {
        for dx in [-12.0, 0.0, 12.0] {
            oval(s, hx + dx * (1.0 + big * 0.5), hy - 13.0 - 6.0 * big + f32::abs(dx) * 0.25, 6.0 + 4.0 * big, 7.0 + 5.0 * big, LIMB);
        }
        blob(s, hx, hy, 18.0 + 14.0 * big, 17.0 + 11.0 * big, "#ff9ed8", LIMB);
    }
}

/// Gładki, płaski Aksel.
fn draw(widget: &Zywy, s: &gtk::Snapshot, f: &Frame, with_card: bool) {
    let (t, p) = (f.t, f.pose);
    let (breath, hop) = (f.breath(), f.hop());
    let squash = 1.0 + breath * 0.012;

    oval(s, 200.0, 372.0, 105.0 + hop * 0.6, 12.0, "rgba(20,6,50,0.32)");
    props_back(s, f);
    s.save();
    s.translate(&graphene::Point::new(200.0, 368.0 + hop));
    s.scale(2.0 - squash, squash);
    s.translate(&graphene::Point::new(-200.0, -368.0));

    // Ogon
    s.save();
    s.translate(&graphene::Point::new(240.0, 340.0));
    s.rotate((t * if f.mood == Mood::Happy { 9.0 } else { 2.1 }).sin() * 6.0);
    s.translate(&graphene::Point::new(-240.0, -340.0));
    fill(s, &svg("M235 310C300 345 350 320 352 262C372 330 322 385 228 355Z"), "#f257cf");
    fill(s, &svg("M352 262C372 330 322 385 228 355C318 368 356 322 352 262Z"), "#d63fb4");
    s.restore();

    blob(s, 200.0, 300.0, 68.0, 62.0, "#ffbfe3", "#f586c8");
    blob(s, 200.0, 313.0, 41.0, 40.0, "#ffe8f4", "#ffc5e4");
    for x in [160.0, 240.0] {
        blob(s, x, 354.0, 31.0, 17.0, "#ff9ed8", "#e965b8");
    }

    // Głowa ze skrzelami i buzią
    s.save();
    s.translate(&graphene::Point::new(200.0, 270.0 + breath * 2.5));
    s.rotate(p.tilt + (t * 0.9).sin() * 1.2);
    s.translate(&graphene::Point::new(-200.0, -270.0));
    let swing = (t * 3.1).sin() * 3.5 + hop * 0.25;
    for (i, (x, y, angle)) in [(108.0, 130.0, 222.0), (94.0, 168.0, 197.0), (100.0, 206.0, 166.0)].into_iter().enumerate() {
        let d = swing * (1.0 + i as f32 * 0.35) - p.frown * 14.0;
        let glow = if matches!(f.mood, Mood::Strong | Mood::Listen | Mood::Fetch) { 0.5 + 0.5 * (t * 6.0 - i as f32 * 1.4).sin() } else { 0.0 };
        gill(s, x, y, angle - d, 48.0, glow);
        gill(s, 400.0 - x, y, 180.0 - angle + d, 48.0, glow);
    }
    blob(s, 200.0, 175.0, 128.0, 102.0, "#ffc4e6", "#fb8fcf");
    oval(s, 156.0, 104.0, 36.0, 17.0, "rgba(255,255,255,0.28)");

    let (lx, ly) = f.look;
    for (x, shut) in [(146.0, p.shut.0.max(f.blink())), (254.0, p.shut.1.max(f.blink()))] {
        let y = 172.0;
        if p.happy > 0.5 {
            stroke(s, &svg(&format!("M{} {}Q{x} {} {} {}", x - 17.0, y + 7.0, y - 16.0, x + 17.0, y + 7.0)), 8.0, INK);
        } else if shut > 0.6 {
            stroke(s, &svg(&format!("M{} {y}Q{x} {} {} {y}", x - 17.0, y + 15.0, x + 17.0)), 7.0, INK);
        } else {
            let open = 1.0 - shut;
            oval(s, x + lx, y + ly, 19.0, 19.0 * open.max(0.15), INK);
            oval(s, x + lx + 6.0, y + ly - 7.0 * open, 6.5, 6.5 * open, "#ffffff");
            oval(s, x + lx - 6.0, y + ly + 7.0 * open, 2.8, 2.8 * open, "rgba(255,255,255,0.8)");
        }
        if p.frown > 0.4 {
            let inner = if x < 200.0 { 1.0 } else { -1.0 };
            stroke(s, &svg(&format!("M{} {}L{} {}", x - 16.0 * inner, y - 25.0, x + 16.0 * inner, y - 37.0)), 6.0 * p.frown, INK);
        }
    }
    for x in [118.0, 282.0] {
        oval(s, x, 207.0, 19.0, 11.0, "rgba(242,87,207,0.55)");
    }
    if p.open_mouth > 0.25 {
        let o = p.open_mouth;
        fill(s, &svg(&format!("M{} 198Q200 {} {} 198Z", 200.0 - 27.0 * o, 198.0 + 52.0 * o, 200.0 + 27.0 * o)), INK);
        oval(s, 200.0, 198.0 + 18.0 * o, 13.0 * o, 7.0 * o, "#ff7fb8");
    } else {
        let bend = 224.0 - p.frown * 30.0;
        stroke(s, &svg(&format!("M176 {0}Q200 {bend} 224 {0}", 198.0 + p.frown * 14.0)), 6.5, INK);
    }
    if f.mood == Mood::Serious {
        // Okulary do czytania drobnego druku.
        s.push_opacity(f64::from(p.prop));
        for x in [146.0, 254.0] {
            stroke(s, &rounded(x - 34.0, 146.0, 68.0, 52.0, 18.0), 7.0, "#2a0f5c");
        }
        stroke(s, &svg("M180 164Q200 154 220 164"), 7.0, "#2a0f5c");
        s.pop();
    }
    s.restore();

    // Trzymając legitymację, ramiona są za nią, a na brzegach widać tylko łapki.
    let holding = p.card > 0.5;
    if holding {
        arms(s, &p);
    }
    if p.card > 0.02 && with_card {
        card(widget, s, f);
    }
    if !holding {
        arms(s, &p);
    }
    paws(s, &p);
    s.restore();
    props_front(widget, s, f);
}

/// Legitymacja z imieniem, na żywo.
fn card(widget: &Zywy, s: &gtk::Snapshot, f: &Frame) {
    let imp = widget.imp();
    let up = f.pose.card;
    s.save();
    s.translate(&graphene::Point::new(200.0, 392.0 - 76.0 * up + f.breath() * 2.0));
    s.rotate((1.0 - up) * -14.0 + (f.t * 1.7).sin() * 1.4);
    s.push_opacity(f64::from(up.min(1.0)));
    stroke(s, &svg("M-34 -52L0 -86L34 -52"), 7.0, "#8e3fc4");
    let body = rounded(-106.0, -56.0, 212.0, 106.0, 16.0);
    fill(s, &body, "#ffffff");
    fill(s, &svg("M-106 -40Q-106 -56 -90 -56H90Q106 -56 106 -40V-30H-106Z"), "#8e3fc4");
    text(widget, s, "CrystalOS", -94.0, -52.0, 16.0, pango::Weight::Heavy, 190.0, "#ffffff");
    blob(s, -68.0, 8.0, 26.0, 26.0, "#ffc4e6", "#fb8fcf");
    for x in [-77.0, -59.0] {
        oval(s, x, 5.0, 4.0, 4.0, INK);
    }
    stroke(s, &svg("M-76 16Q-68 24 -60 16"), 3.0, INK);
    let name = imp.name.borrow();
    let shown = if name.is_empty() { tr("Twoje imię") } else { &name };
    text(widget, s, shown, -34.0, -20.0, 24.0, pango::Weight::Heavy, 132.0, if name.is_empty() { "#b9b3d6" } else { INK });
    let login = imp.login.borrow();
    if !login.is_empty() {
        text(widget, s, &format!("@{login}"), -34.0, 12.0, 15.0, pango::Weight::Bold, 132.0, "#8e3fc4");
    }
    stroke(s, &body, 5.0, "#2a0f5c");
    s.pop();
    s.restore();
}

fn crystal(s: &gtk::Snapshot, x: f32, y: f32, w: f32, h: f32, light: &str, dark: &str) {
    fill(s, &svg(&format!("M{x} {}L{} {}L{} {y}L{x} {y}Z", y - h, x - w / 2.0, y - h * 0.7, x - w * 0.4)), light);
    fill(s, &svg(&format!("M{x} {}L{} {}L{} {y}L{x} {y}Z", y - h, x + w / 2.0, y - h * 0.7, x + w * 0.4)), dark);
}

/// Rekwizyty za Akselem.
fn props_back(s: &gtk::Snapshot, f: &Frame) {
    let t = f.t;
    s.push_opacity(f64::from(f.pose.prop));
    match f.mood {
        Mood::Listen => {
            for i in 0..3 {
                let life = (t * 0.9 + i as f32 / 3.0).fract();
                let r = 28.0 + life * 58.0;
                s.push_opacity(f64::from(1.0 - life));
                for (x, side) in [(46.0, -1.0), (354.0, 1.0)] {
                    stroke(s, &svg(&format!("M{x} {}Q{} 150 {x} {}", 150.0 - r * 0.6, x + side * r * 0.7, 150.0 + r * 0.6)), 7.0, "#8fd8ff");
                }
                s.pop();
            }
        }
        Mood::Tower => {
            // Wieża rośnie klocek po klocku i buduje się od nowa.
            let count = ((t * 1.4) as usize % 8) + 1;
            for i in 0..count {
                let y = 372.0 - i as f32 * 34.0;
                let (light, dark) = [("#ff8fd0", "#c24fd0"), ("#b79bff", "#6a3fc0"), ("#8fe3ff", "#3f8fd0")][i % 3];
                crystal(s, 36.0 + (i as f32 * 2.3).sin() * 5.0, y, 46.0, 38.0, light, dark);
            }
        }
        _ => {}
    }
    s.pop();
}

/// Rekwizyty przed Akselem.
fn props_front(widget: &Zywy, s: &gtk::Snapshot, f: &Frame) {
    let (t, p) = (f.t, f.pose);
    s.push_opacity(f64::from(p.prop));
    match f.mood {
        Mood::Think => {
            for (i, (x, y, r)) in [(318.0, 108.0, 9.0), (344.0, 78.0, 15.0), (362.0, 34.0, 30.0)].into_iter().enumerate() {
                let bob = (t * 2.0 + i as f32).sin() * 4.0;
                blob(s, x, y + bob, r * 1.15, r, "#ffffff", "#d9d4ee");
            }
            text(widget, s, "?", 350.0, 10.0, 40.0, pango::Weight::Heavy, 40.0, INK);
        }
        Mood::Measure => {
            let (a, b) = (p.left, p.right);
            stroke(s, &svg(&format!("M{} {}L{} {}", a.0, a.1, b.0, b.1)), 22.0, "#ffd35c");
            let mut x = a.0 + 20.0;
            while x < b.0 - 12.0 {
                stroke(s, &svg(&format!("M{x} {}v9", a.1 - 9.0)), 3.0, "#6a4a00");
                x += 14.0;
            }
            paws(s, &p);
        }
        Mood::Fetch => {
            let y = 312.0 + (t * 6.0).sin() * 4.0;
            let drop = (t * 1.3).fract();
            sparkle(s, 200.0, y - 120.0 + drop * 100.0, 22.0, "#8fe3ff");
            fill(s, &rounded(146.0, y - 30.0, 108.0, 62.0, 10.0), "#c98b4a");
            fill(s, &svg(&format!("M146 {0}H254L240 {1}H160Z", y - 30.0, y - 14.0)), "#a86b32");
            stroke(s, &svg(&format!("M200 {}v28m-14 -13l14 13l14 -13", y - 6.0)), 8.0, "#ffffff");
            paws(s, &p);
        }
        Mood::Wait => {
            let turn = (t % 3.0 - 2.4).max(0.0) / 0.6 * 180.0;
            s.save();
            s.translate(&graphene::Point::new(p.right.0 + 26.0, p.right.1 - 24.0));
            s.rotate(turn);
            fill(s, &svg("M-24 -34H24L4 0L24 34H-24L-4 0Z"), "#dff4ff");
            let level = (t % 3.0 / 2.4).min(1.0);
            fill(s, &svg(&format!("M{0} {1}H{2}L0 0Z", -18.0 * (1.0 - level), -26.0 * (1.0 - level), 18.0 * (1.0 - level))), "#ffd35c");
            fill(s, &svg(&format!("M-19 31H19L0 {}Z", 31.0 - 28.0 * level)), "#ffd35c");
            for y in [-36.0, 36.0] {
                stroke(s, &svg(&format!("M-27 {y}H27")), 9.0, "#8e3fc4");
            }
            s.restore();
        }
        Mood::Error => {
            let shake = (t * 14.0).sin() * 5.0 * (1.0 - (f.age % 2.5) / 2.5);
            text(widget, s, "!", 340.0 + shake, 30.0, 76.0, pango::Weight::Heavy, 40.0, "#ffd35c");
        }
        Mood::Sleep => {
            for i in 0..3 {
                let life = (t * 0.35 + i as f32 / 3.0).fract();
                s.push_opacity(f64::from((1.0 - life).min(life * 4.0)));
                text(widget, s, "z", 296.0 + life * 70.0, 120.0 - life * 100.0, 22.0 + life * 34.0, pango::Weight::Heavy, 60.0, "#cfe4ff");
                s.pop();
            }
        }
        Mood::Weak => {
            let b = f.breath();
            fill(s, &svg(&format!("M322 {0}Q340 {1} 322 {2}Q304 {1} 322 {0}Z", 108.0 + b * 3.0, 138.0 + b * 3.0, 146.0 + b * 3.0)), "#8fd8ff");
        }
        Mood::Strong => {
            for i in 0..7 {
                let n = i as f32;
                let life = (t * 0.9 + n * 0.143).fract();
                let angle = n * 0.9;
                sparkle(s, 200.0 + (150.0 + life * 45.0) * angle.cos(), 200.0 - (120.0 + life * 50.0) * angle.sin().abs(), 15.0 * (1.0 - life), "#fff6a8");
            }
        }
        Mood::Happy => {
            for i in 0..40 {
                let n = i as f32;
                let fall = (f.age * (0.25 + (i % 5) as f32 * 0.07) + n * 0.137).fract();
                let x = (n * 97.0) % 430.0 - 15.0 + (t * 2.0 + n).sin() * 12.0;
                s.save();
                s.translate(&graphene::Point::new(x, -40.0 + fall * 420.0));
                s.rotate(t * 220.0 + n * 40.0);
                fill(s, &rounded(-6.0, -3.0, 12.0, 6.0, 1.0), ["#ffd35c", "#8fe3ff", "#a6f08a", "#ff8fd0", "#b79bff"][i % 5]);
                s.restore();
            }
        }
        _ => {}
    }
    s.pop();
}

glib::wrapper! {
    pub struct Zywy(ObjectSubclass<imp::Zywy>)
        @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Zywy {
    pub fn new() -> Zywy {
        let zywy: Zywy = glib::Object::builder().property("accessible-role", gtk::AccessibleRole::Presentation).build();
        zywy.imp().size.set((300, 300));
        zywy.add_tick_callback(|zywy, clock| {
            zywy.tick(clock.frame_time());
            glib::ControlFlow::Continue
        });
        // Gdy nic nie wpisujesz, oczy idą za kursorem.
        let motion = gtk::EventControllerMotion::new();
        let weak = zywy.downgrade();
        motion.connect_motion(move |_, x, _| {
            if let Some(z) = weak.upgrade() {
                z.wake();
                z.imp().look_goal.set(Some((x as f32 / z.width().max(1) as f32 - 0.5) * 18.0));
            }
        });
        zywy.add_controller(motion);
        zywy
    }

    fn frame(&self) -> Frame {
        let imp = self.imp();
        let t = imp.time.get();
        let mut mood = imp.mood.get();
        // Po minucie bezczynności na spokojnych stronach Aksel przysypia.
        if t - imp.active.get() > 60.0 && matches!(mood, Mood::Idle | Mood::Wave | Mood::Think | Mood::Serious) {
            mood = Mood::Sleep;
        }
        let pose = imp.pose.get().unwrap_or_else(|| target(mood, t));
        Frame { t, pose, mood, age: t - imp.since.get(), look: imp.look.get() }
    }

    fn tick(&self, now: i64) {
        let imp = self.imp();
        let dt = ((now - imp.last.replace(now)) as f32 / 1e6).clamp(0.0, 0.05);
        let mood = self.frame().mood;
        let moving = self.settings().is_gtk_enable_animations();
        if moving {
            imp.time.set(imp.time.get() + dt);
        }
        let mut goal = target(mood, imp.time.get());
        let mut pose = imp.pose.get().unwrap_or(goal);
        // „Machanie” ma machać od razu, więc wolne wygładzanie dotyczy tylko zmian nastroju.
        if moving {
            if imp.time.get() - imp.since.get() < 0.06 {
                pose.prop = 0.0;
            }
            goal.prop = 1.0;
            step(&mut pose, &goal, dt);
        } else {
            pose = goal;
        }
        let (x, y) = imp.look.get();
        let (gx, gy) = match (mood, imp.look_goal.get()) {
            (Mood::Card, Some(gx)) => (gx, 7.0),
            (Mood::Think, _) => (6.0, -9.0),
            (Mood::Idle | Mood::Wave, Some(gx)) => (gx, 0.0),
            _ => (0.0, 0.0),
        };
        imp.look.set((ease(x, gx, dt), ease(y, gy, dt)));
        imp.pose.set(Some(pose));
        self.queue_draw();
    }

    pub fn wake(&self) {
        self.imp().active.set(self.imp().time.get());
    }

    pub fn set_mood(&self, mood: Mood) {
        self.wake();
        if self.imp().mood.replace(mood) != mood {
            self.imp().since.set(self.imp().time.get());
        }
    }

    /// Sposób rysowania, rozmiar w interfejsie i czcionka napisów (`None` = systemowa).
    pub fn set_look(&self, style: Style, width: i32, height: i32, font: Option<&str>) {
        self.imp().style.set(style);
        self.imp().size.set((width, height));
        self.imp().font.replace(font.map(str::to_string));
        self.queue_resize();
    }

    /// Imię i login na legitymacji; oczy idą za końcem wpisywanego tekstu.
    pub fn set_card(&self, name: &str, login: &str) {
        self.wake();
        let imp = self.imp();
        imp.name.replace(name.into());
        imp.login.replace(login.into());
        imp.look_goal.set(Some((name.chars().count() as f32 - 7.0).clamp(-9.0, 9.0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pose_glides_to_the_goal_at_any_refresh_rate() {
        let goal = target(Mood::Cover, 0.0);
        let (mut slow, mut fast) = (REST, REST);
        for _ in 0..30 {
            step(&mut slow, &goal, 1.0 / 60.0);
        }
        for _ in 0..72 {
            step(&mut fast, &goal, 1.0 / 144.0);
        }
        assert!((slow.left.1 - fast.left.1).abs() < 0.5);
        assert!((slow.left.1 - goal.left.1).abs() < 2.0 && slow.shut.0 > 0.99);
    }
}
