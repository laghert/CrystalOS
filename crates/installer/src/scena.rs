//! Tło instalatora: akwarium Aksela. Woda, promienie, bąbelki i kryształy na dnie.

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk};

mod imp {
    use super::*;
    use std::cell::Cell;

    #[derive(Default)]
    pub struct Scena {
        pub time: Cell<f64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Scena {
        const NAME: &'static str = "CrystalScena";
        type Type = super::Scena;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Scena {}

    impl WidgetImpl for Scena {
        fn snapshot(&self, s: &gtk::Snapshot) {
            let (w, h) = (self.obj().width() as f32, self.obj().height() as f32);
            let t = self.time.get() as f32;
            let all = graphene::Rect::new(0.0, 0.0, w, h);
            let stop = |at: f32, c: &str| gsk::ColorStop::new(at, rgba(c));
            s.append_linear_gradient(
                &all,
                &graphene::Point::new(0.0, 0.0),
                &graphene::Point::new(0.0, h),
                &[stop(0.0, "#6fd3ff"), stop(0.38, "#6a7bff"), stop(0.75, "#5b2fae"), stop(1.0, "#35166e")],
            );
            // Promienie z powierzchni, powoli się kołyszą.
            for i in 0..5 {
                let x = w * (0.08 + 0.21 * i as f32) + (t * 0.25 + i as f32 * 1.7).sin() * 40.0;
                let wide = 34.0 + 26.0 * ((i * 7) % 3) as f32;
                let ray = gsk::PathBuilder::new();
                ray.move_to(x, -10.0);
                ray.line_to(x + wide, -10.0);
                ray.line_to(x + wide * 2.6 - 190.0, h);
                ray.line_to(x - 230.0, h);
                ray.close();
                s.append_fill(&ray.to_path(), gsk::FillRule::Winding, &rgba("rgba(255,255,255,0.07)"));
            }
            // Bąbelki.
            for i in 0..26 {
                let f = i as f32;
                let r = 3.0 + ((i * 37) % 13) as f32;
                let x = (f * 211.0) % w + (t * 1.3 + f).sin() * 9.0;
                let y = h + 40.0 - ((t * (16.0 + (i % 5) as f32 * 9.0) + f * 97.0) % (h + 80.0));
                let ring = gsk::PathBuilder::new();
                ring.add_circle(&graphene::Point::new(x, y), r);
                let path = ring.to_path();
                s.append_fill(&path, gsk::FillRule::Winding, &rgba("rgba(255,255,255,0.10)"));
                s.append_stroke(&path, &gsk::Stroke::new(1.6), &rgba("rgba(255,255,255,0.45)"));
                let shine = gsk::PathBuilder::new();
                shine.add_circle(&graphene::Point::new(x - r * 0.35, y - r * 0.35), r * 0.22);
                s.append_fill(&shine.to_path(), gsk::FillRule::Winding, &rgba("rgba(255,255,255,0.85)"));
            }
            // Dno: dwie fale piasku i kępy kryształów.
            for (lift, speed, colour) in [(92.0, 0.6, "#4a1f8c"), (50.0, -0.4, "#2a0f5c")] {
                let dune = gsk::PathBuilder::new();
                dune.move_to(0.0, h);
                dune.line_to(0.0, h - lift);
                let mut x = 0.0;
                while x <= w + 40.0 {
                    dune.line_to(x, h - lift + (x / 130.0 + speed).sin() * 18.0);
                    x += 20.0;
                }
                dune.line_to(w, h);
                dune.close();
                s.append_fill(&dune.to_path(), gsk::FillRule::Winding, &rgba(colour));
            }
            for (i, at) in [0.03_f32, 0.1, 0.42, 0.55].into_iter().enumerate() {
                let tall = 46.0 + 24.0 * ((i * 5) % 4) as f32;
                let (x, y) = (w * at, h - 26.0);
                let sway = (t * 0.8 + i as f32).sin() * 3.0;
                for (dx, k, light, dark) in [(-22.0, 0.65, "#ff8fd0", "#a23bb5"), (0.0, 1.0, "#ffa6dc", "#c24fd0"), (20.0, 0.75, "#b79bff", "#6a3fc0")] {
                    let (cx, th) = (x + dx, tall * k);
                    for (side, colour) in [(-1.0_f32, light), (1.0, dark)] {
                        let face = gsk::PathBuilder::new();
                        face.move_to(cx + sway, y - th);
                        face.line_to(cx + side * 11.0, y - th * 0.7);
                        face.line_to(cx + side * 9.0, y);
                        face.line_to(cx, y);
                        face.close();
                        s.append_fill(&face.to_path(), gsk::FillRule::Winding, &rgba(colour));
                    }
                }
            }
        }
    }
}

fn rgba(text: &str) -> gdk::RGBA {
    gdk::RGBA::parse(text).expect("stały kolor")
}

glib::wrapper! {
    pub struct Scena(ObjectSubclass<imp::Scena>)
        @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Scena {
    pub fn new() -> Scena {
        let scena: Scena = glib::Object::builder()
            .property("accessible-role", gtk::AccessibleRole::Presentation)
            .build();
        scena.add_tick_callback(|scena, clock| {
            if scena.settings().is_gtk_enable_animations() {
                scena.imp().time.set(clock.frame_time() as f64 / 1e6);
                scena.queue_draw();
            }
            glib::ControlFlow::Continue
        });
        scena
    }
}
