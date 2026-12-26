//! Skaluje cały interfejs razem z oknem: projekt ma 1280×800, większy ekran go powiększa.

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{glib, gsk};

const DESIGN: (f32, f32) = (1280.0, 800.0);

/// Powiększenie dla okna `w`×`h`. Poniżej 0,8 litery byłyby nieczytelne.
pub fn factor(w: f32, h: f32) -> f32 {
    (w / DESIGN.0).min(h / DESIGN.1).clamp(0.8, 3.0)
}

mod imp {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct Skala {
        pub child: RefCell<Option<gtk::Widget>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Skala {
        const NAME: &'static str = "CrystalSkala";
        type Type = super::Skala;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Skala {
        fn dispose(&self) {
            if let Some(child) = self.child.take() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for Skala {
        fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (360, 360, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _: i32) {
            let Some(child) = self.child.borrow().clone() else { return };
            let s = factor(width as f32, height as f32);
            let (w, h) = ((width as f32 / s) as i32, (height as f32 / s) as i32);
            child.measure(gtk::Orientation::Horizontal, -1);
            child.allocate(w, h, -1, Some(gsk::Transform::new().scale(s, s)));
        }
    }
}

glib::wrapper! {
    pub struct Skala(ObjectSubclass<imp::Skala>)
        @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Skala {
    pub fn new(child: &impl IsA<gtk::Widget>) -> Skala {
        let skala: Skala = glib::Object::new();
        child.set_parent(&skala);
        skala.imp().child.replace(Some(child.clone().upcast()));
        skala
    }
}

#[cfg(test)]
mod tests {
    use super::factor;

    #[test]
    fn grows_with_the_screen_but_stays_readable() {
        assert_eq!(factor(1280.0, 800.0), 1.0);
        assert_eq!(factor(2560.0, 1440.0), 1.8);
        assert_eq!(factor(800.0, 600.0), 0.8);
    }
}
