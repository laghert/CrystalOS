//! Aksel rysowany na żywo. Poza dochodzi do celu płynnie, więc zmiany nastroju się przenikają,
//! a wszystko chodzi w rytmie odświeżania monitora i jest ostre w każdym rozmiarze.

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, pango};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mood {
    #[default]
    Card,
    Cover,
    Peek,
    Weak,
    Strong,
    Happy,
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
}

const REST: Pose = Pose { left: (124.0, 318.0), right: (276.0, 318.0), card: 0.0, shut: (0.0, 0.0), happy: 0.0, open_mouth: 0.0, frown: 0.0, tilt: 0.0, big_hands: 0.0 };

pub fn target(mood: Mood) -> Pose {
    match mood {
        Mood::Card => Pose { left: (92.0, 322.0), right: (308.0, 322.0), card: 1.0, ..REST },
        Mood::Cover => Pose { left: (150.0, 176.0), right: (250.0, 176.0), shut: (1.0, 1.0), big_hands: 1.0, ..REST },
        Mood::Peek => Pose { left: (150.0, 176.0), right: (292.0, 226.0), shut: (1.0, 0.0), big_hands: 1.0, open_mouth: 0.35, tilt: -6.0, ..REST },
        Mood::Weak => Pose { right: (292.0, 290.0), frown: 1.0, tilt: 7.0, ..REST },
        Mood::Strong => Pose { left: (102.0, 214.0), right: (298.0, 214.0), happy: 1.0, open_mouth: 1.0, ..REST },
        Mood::Happy => Pose { left: (112.0, 250.0), right: (288.0, 250.0), happy: 1.0, open_mouth: 0.7, ..REST },
    }
}

/// Krok w stronę celu niezależny od liczby klatek.
fn ease(from: f32, to: f32, dt: f32) -> f32 {
    from + (to - from) * (1.0 - (-dt * 13.0).exp())
}

pub fn step(p: &mut Pose, goal: &Pose, dt: f32) {
    for (a, b) in [
        (&mut p.left.0, goal.left.0), (&mut p.left.1, goal.left.1), (&mut p.right.0, goal.right.0), (&mut p.right.1, goal.right.1),
        (&mut p.card, goal.card), (&mut p.shut.0, goal.shut.0), (&mut p.shut.1, goal.shut.1), (&mut p.happy, goal.happy),
        (&mut p.open_mouth, goal.open_mouth), (&mut p.frown, goal.frown), (&mut p.tilt, goal.tilt), (&mut p.big_hands, goal.big_hands),
    ] {
        *a = ease(*a, b, dt);
    }
}

mod imp {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    pub struct Zywy {
        pub mood: Cell<Mood>,
        pub pose: Cell<Option<Pose>>,
        pub last: Cell<i64>,
        pub time: Cell<f32>,
        /// Kiedy ostatnio zmienił się nastrój (do podskoku).
        pub since: Cell<f32>,
        pub look: Cell<(f32, f32)>,
        pub look_goal: Cell<Option<f32>>,
        pub name: RefCell<String>,
        pub login: RefCell<String>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Zywy {
        const NAME: &'static str = "CrystalAkselZywy";
        type Type = super::Zywy;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Zywy {}

    impl WidgetImpl for Zywy {
        fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (200, 420, -1, -1)
        }

        fn snapshot(&self, s: &gtk::Snapshot) {
            let (w, h) = (self.obj().width() as f32, self.obj().height() as f32);
            let k = (w / 430.0).min(h / 400.0);
            s.save();
            s.translate(&graphene::Point::new((w - 400.0 * k) / 2.0, h - 385.0 * k));
            s.scale(k, k);
            draw(&self.obj(), s);
            s.restore();
        }
    }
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

fn sparkle(s: &gtk::Snapshot, x: f32, y: f32, r: f32) {
    fill(s, &svg(&format!("M{x} {}Q{x} {y} {} {y}Q{x} {y} {x} {}Q{x} {y} {} {y}Q{x} {y} {x} {}Z", y - r, x + r, y + r, x - r, y - r)), "#fff6a8");
}

#[allow(clippy::too_many_arguments)] // jedno miejsce rysowania tekstu
fn text(widget: &Zywy, s: &gtk::Snapshot, value: &str, x: f32, y: f32, size: f32, weight: pango::Weight, width: f32, colour: &str) {
    let layout = widget.create_pango_layout(Some(value));
    let mut font = pango::FontDescription::new();
    font.set_family("Nunito, Adwaita Sans, Sans");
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

fn draw(widget: &Zywy, s: &gtk::Snapshot) {
    let imp = widget.imp();
    let t = imp.time.get();
    let p = imp.pose.get().unwrap_or_else(|| target(imp.mood.get()));
    let mood = imp.mood.get();
    let breath = (t * TAU / 3.2).sin();
    let age = t - imp.since.get();
    // Sprężysty podskok po radosnej zmianie.
    let hop = if matches!(mood, Mood::Strong | Mood::Happy) && age < 1.6 { -(age * 7.0).sin().abs() * 34.0 * (1.0 - age / 1.6) } else { 0.0 };
    let squash = 1.0 + breath * 0.012;

    oval(s, 200.0, 372.0, 105.0 + hop * 0.6, 12.0, "rgba(20,6,50,0.32)");
    s.save();
    s.translate(&graphene::Point::new(200.0, 368.0 + hop));
    s.scale(2.0 - squash, squash);
    s.translate(&graphene::Point::new(-200.0, -368.0));

    // Ogon
    s.save();
    s.translate(&graphene::Point::new(240.0, 340.0));
    s.rotate((t * 2.1).sin() * 6.0);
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
        let glow = if mood == Mood::Strong { 0.5 + 0.5 * (t * 6.0 + i as f32).sin() } else { 0.0 };
        gill(s, x, y, angle - d, 48.0, glow);
        gill(s, 400.0 - x, y, 180.0 - angle + d, 48.0, glow);
    }
    blob(s, 200.0, 175.0, 128.0, 102.0, "#ffc4e6", "#fb8fcf");
    oval(s, 156.0, 104.0, 36.0, 17.0, "rgba(255,255,255,0.28)");

    let blink = if (t % 4.3) > 4.14 { 1.0 } else { 0.0 };
    let (lx, ly) = imp.look.get();
    for (x, shut) in [(146.0, p.shut.0.max(blink)), (254.0, p.shut.1.max(blink))] {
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
    s.restore();

    // Trzymając legitymację, ramiona są za nią, a na brzegach widać tylko łapki.
    let holding = p.card > 0.5;
    if holding {
        arms(s, &p);
    }
    // Legitymacja z imieniem, na żywo
    if p.card > 0.02 {
        let up = p.card;
        s.save();
        s.translate(&graphene::Point::new(200.0, 392.0 - 76.0 * up + breath * 2.0));
        s.rotate((1.0 - up) * -14.0 + (t * 1.7).sin() * 1.4);
        s.push_opacity(f64::from(up.min(1.0)));
        stroke(s, &svg("M-34 -52L0 -86L34 -52"), 7.0, "#8e3fc4");
        let card = gsk::PathBuilder::new();
        card.add_rounded_rect(&gsk::RoundedRect::from_rect(graphene::Rect::new(-106.0, -56.0, 212.0, 106.0), 16.0));
        let card = card.to_path();
        fill(s, &card, "#ffffff");
        fill(s, &svg("M-106 -40Q-106 -56 -90 -56H90Q106 -56 106 -40V-30H-106Z"), "#8e3fc4");
        text(widget, s, "CrystalOS", -94.0, -52.0, 16.0, pango::Weight::Heavy, 190.0, "#ffffff");
        blob(s, -68.0, 8.0, 26.0, 26.0, "#ffc4e6", "#fb8fcf");
        for x in [-77.0, -59.0] {
            oval(s, x, 5.0, 4.0, 4.0, INK);
        }
        stroke(s, &svg("M-76 16Q-68 24 -60 16"), 3.0, INK);
        let name = imp.name.borrow();
        let shown = if name.is_empty() { "Twoje imię" } else { &name };
        text(widget, s, shown, -34.0, -20.0, 24.0, pango::Weight::Heavy, 132.0, if name.is_empty() { "#b9b3d6" } else { INK });
        let login = imp.login.borrow();
        if !login.is_empty() {
            text(widget, s, &format!("@{login}"), -34.0, 12.0, 15.0, pango::Weight::Bold, 132.0, "#8e3fc4");
        }
        stroke(s, &card, 5.0, "#2a0f5c");
        s.pop();
        s.restore();
    }

    if !holding {
        arms(s, &p);
    }
    paws(s, &p);
    s.restore();

    if mood == Mood::Weak {
        // Kropla potu
        fill(s, &svg(&format!("M322 {0}Q340 {1} 322 {2}Q304 {1} 322 {0}Z", 108.0 + breath * 3.0, 138.0 + breath * 3.0, 146.0 + breath * 3.0)), "#8fd8ff");
    }
    if mood == Mood::Strong {
        for i in 0..7 {
            let f = i as f32;
            let life = (t * 0.9 + f * 0.143).fract();
            let angle = f * 0.9;
            sparkle(s, 200.0 + (150.0 + life * 45.0) * angle.cos(), 200.0 - (120.0 + life * 50.0) * angle.sin().abs(), 15.0 * (1.0 - life));
        }
    }
}

glib::wrapper! {
    pub struct Zywy(ObjectSubclass<imp::Zywy>)
        @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Zywy {
    pub fn new() -> Zywy {
        let zywy: Zywy = glib::Object::builder().property("accessible-role", gtk::AccessibleRole::Presentation).build();
        zywy.add_tick_callback(|zywy, clock| {
            zywy.tick(clock.frame_time());
            glib::ControlFlow::Continue
        });
        // Gdy nic nie wpisujesz, oczy idą za kursorem.
        let motion = gtk::EventControllerMotion::new();
        let weak = zywy.downgrade();
        motion.connect_motion(move |_, x, _| {
            if let Some(z) = weak.upgrade() {
                z.imp().look_goal.set(Some((x as f32 / z.width().max(1) as f32 - 0.5) * 18.0));
            }
        });
        zywy.add_controller(motion);
        zywy
    }

    fn tick(&self, now: i64) {
        let imp = self.imp();
        let dt = ((now - imp.last.replace(now)) as f32 / 1e6).clamp(0.0, 0.05);
        let goal = target(imp.mood.get());
        let mut pose = imp.pose.get().unwrap_or(goal);
        if self.settings().is_gtk_enable_animations() {
            imp.time.set(imp.time.get() + dt);
            step(&mut pose, &goal, dt);
        } else {
            pose = goal;
        }
        let (x, y) = imp.look.get();
        let (gx, gy) = match imp.look_goal.get() {
            Some(gx) if imp.mood.get() == Mood::Card => (gx, 7.0),
            _ => (0.0, 0.0),
        };
        imp.look.set((ease(x, gx, dt), ease(y, gy, dt)));
        imp.pose.set(Some(pose));
        self.queue_draw();
    }

    pub fn set_mood(&self, mood: Mood) {
        if self.imp().mood.replace(mood) != mood {
            self.imp().since.set(self.imp().time.get());
        }
    }

    /// Imię i login na legitymacji; oczy idą za końcem wpisywanego tekstu.
    pub fn set_card(&self, name: &str, login: &str) {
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
        let goal = target(Mood::Cover);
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
