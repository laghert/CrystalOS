//! Język, klawiatura i strefa czasowa.

use super::*;
use crate::ui::retranslate;

pub const LOCALES: [(&str, &str); 4] = [("Polski", "pl_PL.UTF-8"), ("English", "en_US.UTF-8"), ("Deutsch", "de_DE.UTF-8"), ("Українська", "uk_UA.UTF-8")];

pub const LAYOUTS: [(&str, &str); 4] = [("Polski (programisty)", "pl"), ("US", "us"), ("Niemiecki", "de"), ("Ukraiński", "ua")];

/// Powitanie w każdym z języków i to, co Aksel mówi po wyborze.
const GREETINGS: [(&str, &str); 4] = [("Cześć!", "Super, mówimy po polsku."), ("Hello!", "Great, English it is!"), ("Hallo!", "Prima, auf Deutsch!"), ("Привіт!", "Чудово, українською!")];

const COLOURS: [&str; 4] = ["blue", "teal", "indigo", "purple"];

/// Skróty zamiast flag: flaga to państwo, a nie język.
const CODES: [&str; 4] = ["PL", "EN", "DE", "UA"];

pub(super) fn region(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(12);
    let mut first: Option<gtk::ToggleButton> = None;
    let mut tiles = Vec::new();
    for (i, ((name, locale), (hello, reply))) in LOCALES.into_iter().zip(GREETINGS).enumerate() {
        let u = ui.clone();
        let code = badge(CODES[i], COLOURS[i]);
        let tile = choice_with(&code, hello, name, ui.cfg.borrow().locale == locale, first.as_ref(), move |on| {
            if on {
                u.cfg.borrow_mut().locale = locale.into();
                retranslate(&u, reply);
            }
        });
        tile.add_css_class("c-lang");
        tile.update_property(&[gtk::accessible::Property::Label(name)]);
        first.get_or_insert_with(|| tile.clone());
        tiles.push(tile.upcast());
    }
    body.append(&grid(2, tiles));

    let u = ui.clone();
    let selected = LAYOUTS.iter().position(|l| l.1 == ui.cfg.borrow().keyboard).unwrap_or(0) as u32;
    let names = LAYOUTS.map(|l| tr(l.0));
    let keyboard = dropdown(&names, selected, move |i| u.cfg.borrow_mut().keyboard = LAYOUTS[i].1.into());
    let zones = system::timezones();
    let names: Vec<&str> = zones.iter().map(String::as_str).collect();
    let selected = zones.iter().position(|z| *z == ui.cfg.borrow().timezone).unwrap_or(0);
    ui.cfg.borrow_mut().timezone = zones[selected].clone();
    let (u, list) = (ui.clone(), zones.clone());
    let zone = dropdown(&names, selected as u32, move |i| {
        if let Some(z) = list.get(i) {
            u.cfg.borrow_mut().timezone = z.clone();
        }
    });
    zone.set_expression(Some(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string")));
    zone.set_enable_search(true);
    zone.set_search_match_mode(gtk::StringFilterMatchMode::Substring);
    body.append(&grid(2, [
        field(tr("Układ klawiatury"), "input-keyboard-symbolic", "slate", &keyboard).upcast(),
        field(tr("Strefa czasowa"), "preferences-system-time-symbolic", "orange", &zone).upcast(),
    ]));
    body
}
