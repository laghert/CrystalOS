//! Aksel: gotowe klatki z arkuszy PNG, rysowane natywnie w zegarze okna.

use crate::klatki::{ANIMS, FPS, SIZE};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene};

mod imp {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    #[derive(Default)]
    pub struct Aksel {
        pub textures: RefCell<HashMap<&'static str, gdk::Texture>>,
        pub current: Cell<usize>,
        pub then: Cell<Option<usize>>,
        /// Czas pierwszej klatki w mikrosekundach; 0 = jeszcze nie ruszyła.
        pub start: Cell<i64>,
        pub frame: Cell<usize>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Aksel {
        const NAME: &'static str = "CrystalAksel";
        type Type = super::Aksel;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Aksel {}

    impl WidgetImpl for Aksel {
        fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (SIZE, SIZE, -1, -1)
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let (name, png, ..) = ANIMS[self.current.get()];
            let texture = self
                .textures
                .borrow_mut()
                .entry(name)
                .or_insert_with(|| gdk::Texture::from_bytes(&glib::Bytes::from_static(png)).expect("wbudowany PNG"))
                .clone();
            let frame = self.frame.get();
            let size = SIZE as f32;
            let (w, h) = (self.obj().width() as f32, self.obj().height() as f32);
            let scale = (w / size).min(h / size);
            snapshot.save();
            snapshot.translate(&graphene::Point::new((w - size * scale) / 2.0, h - size * scale));
            snapshot.scale(scale, scale);
            snapshot.push_clip(&graphene::Rect::new(0.0, 0.0, size, size));
            let x = -((frame % 8) as f32) * size;
            let y = -((frame / 8) as f32) * size;
            snapshot.append_texture(&texture, &graphene::Rect::new(x, y, texture.width() as f32, texture.height() as f32));
            snapshot.pop();
            snapshot.restore();
        }
    }
}

glib::wrapper! {
    pub struct Aksel(ObjectSubclass<imp::Aksel>)
        @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

fn index(name: &str) -> usize {
    ANIMS.iter().position(|a| a.0 == name).unwrap_or(0)
}

/// Która klatka po `seconds` od startu: animacje „raz” zatrzymują się na ostatniej.
fn frame_at(seconds: f64, count: usize, once: bool) -> usize {
    let frame = (seconds.max(0.0) * FPS) as usize;
    if once { frame.min(count - 1) } else { frame % count }
}

impl Aksel {
    pub fn new() -> Aksel {
        let aksel: Aksel = glib::Object::builder()
            .property("accessible-role", gtk::AccessibleRole::Presentation)
            .build();
        aksel.add_tick_callback(|aksel, clock| {
            aksel.tick(clock.frame_time());
            glib::ControlFlow::Continue
        });
        aksel
    }

    fn tick(&self, now: i64) {
        let imp = self.imp();
        if imp.start.get() == 0 {
            imp.start.set(now);
        }
        // Wyłączone animacje w systemie: jedna poza, bez ruchu.
        let still = !self.settings().is_gtk_enable_animations();
        let elapsed = (now - imp.start.get()) as f64 / 1e6;
        let (_, _, count, once) = ANIMS[imp.current.get()];
        if let Some(next) = imp.then.get()
            && elapsed * FPS >= count as f64
        {
            imp.then.set(None);
            imp.current.set(next);
            imp.start.set(now);
            imp.frame.set(0);
            self.queue_draw();
            return;
        }
        let frame = if still { count * 2 / 3 } else { frame_at(elapsed, count, once) };
        if frame != imp.frame.replace(frame) {
            self.queue_draw();
        }
    }

    /// Gra animację `name`; `then` to ta, która ma wejść po jednym przebiegu.
    pub fn play(&self, name: &str, then: Option<&str>) {
        let imp = self.imp();
        let next = index(name);
        imp.then.set(then.map(index));
        if imp.current.replace(next) != next || then.is_some() {
            imp.start.set(0);
            imp.frame.set(0);
            self.queue_draw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_loop_or_stop_and_every_animation_exists() {
        assert_eq!(frame_at(0.0, 30, false), 0);
        assert_eq!(frame_at(1.5, 30, false), 15);
        assert_eq!(frame_at(9.0, 30, true), 29);
        for name in ["idle", "sleep", "wave", "listen", "sad", "badge", "cover", "peek", "weak", "strong",
                     "measure", "lock", "serious", "think", "fetch", "wait", "tower", "error", "party"] {
            assert_eq!(ANIMS[index(name)].0, name);
        }
    }
}
