//! Okienko z pytaniem na środku instalatora, bez libadwaity. Rysuje się w tym samym oknie,
//! więc w kiosku nie może uciec pod spód ani na drugi monitor.

use crate::widgets::{column, label, row};
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::cell::RefCell;
use std::rc::Rc;

/// Przycisk okienka; `run` wykonuje się po zamknięciu.
pub struct Answer {
    pub label: String,
    pub class: &'static str,
    pub run: Box<dyn Fn()>,
}

#[derive(Clone)]
pub struct Dialog(Rc<RefCell<Option<Close>>>);

struct Close {
    overlay: gtk::Overlay,
    layer: gtk::Box,
    window: gtk::Window,
    default: Option<gtk::Widget>,
}

impl Dialog {
    pub fn close(&self) {
        let Some(c) = self.0.borrow_mut().take() else { return };
        c.overlay.remove_overlay(&c.layer);
        if let Some(under) = c.overlay.child() {
            under.set_sensitive(true);
        }
        c.window.set_default_widget(c.default.as_ref());
    }
}

/// Pierwsza odpowiedź to rezygnacja (także klawisz Esc), ostatnia jest domyślna pod Enter,
/// chyba że coś niszczy.
pub fn ask(parent: &impl IsA<gtk::Widget>, title: &str, body: &str, extra: Option<&gtk::Widget>, focus: Option<&gtk::Widget>, answers: Vec<Answer>) -> Option<Dialog> {
    let window = parent.root().and_downcast::<gtk::Window>()?;
    let overlay = window.child().and_downcast::<gtk::Overlay>()?;
    let card = column(12);
    card.add_css_class("c-dialog");
    card.set_width_request(420);
    card.set_halign(gtk::Align::Center);
    card.set_valign(gtk::Align::Center);
    card.set_vexpand(true);
    card.set_hexpand(true);
    card.append(&label(title, "c-option-title"));
    if !body.is_empty() {
        let text = label(body, "c-option-note");
        text.set_max_width_chars(44);
        card.append(&text);
    }
    if let Some(extra) = extra {
        card.append(extra);
    }
    let buttons = row(10);
    buttons.set_halign(gtk::Align::End);
    card.append(&buttons);
    let layer = column(0);
    layer.add_css_class("c-scrim");
    layer.append(&card);

    let dialog = Dialog(Rc::default());
    let previous = window.default_widget();
    let count = answers.len();
    let mut default = None;
    let mut first = None;
    for (i, answer) in answers.into_iter().enumerate() {
        let button = gtk::Button::builder().label(&answer.label).css_classes(["c-button"]).build();
        if !answer.class.is_empty() {
            button.add_css_class(answer.class);
        }
        let d = dialog.clone();
        let run = Rc::new(answer.run);
        button.connect_clicked(move |_| {
            d.close();
            run();
        });
        buttons.append(&button);
        if i == 0 {
            first = Some(button.clone());
        }
        if i + 1 == count && answer.class != "danger" {
            default = Some(button.clone());
        }
    }
    if let Some(under) = overlay.child() {
        under.set_sensitive(false);
    }
    overlay.add_overlay(&layer);
    dialog.0.replace(Some(Close { overlay, layer: layer.clone(), window: window.clone(), default: previous }));
    window.set_default_widget(default.as_ref().or(first.as_ref()));
    let keys = gtk::EventControllerKey::new();
    let d = dialog.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            d.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    layer.add_controller(keys);
    match (focus, first) {
        (Some(w), _) => {
            w.grab_focus();
        }
        (None, Some(b)) => {
            b.grab_focus();
        }
        _ => {}
    }
    Some(dialog)
}
