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
    // Pole do wypróbowania klawiatury, zanim przyjdzie wpisać hasło.
    let test = entry("", tr("Wypróbuj: ą ę ł ż y z"));
    test.remove_css_class("c-entry");
    test.add_css_class("c-test");
    test.set_activates_default(false);
    test.update_property(&[gtk::accessible::Property::Label(tr("Test klawiatury"))]);

    let clock = gtk::Label::builder().xalign(0.0).css_classes(["c-clock"]).build();
    let tick: Rc<dyn Fn()> = {
        let (ui, clock) = (ui.clone(), clock.downgrade());
        Rc::new(move || {
            let Some(clock) = clock.upgrade() else { return };
            let zone = gtk::glib::TimeZone::new(Some(&ui.cfg.borrow().timezone));
            let time = gtk::glib::DateTime::now(&zone).ok().and_then(|now| now.format("%H:%M").ok());
            clock.set_label(&time.map_or_else(String::new, |t: gtk::glib::GString| trf("Teraz tam jest {time}", &[("time", &t)])));
        })
    };
    tick();
    let t = tick.clone();
    zone.connect_selected_notify(move |_| t());
    gtk::glib::timeout_add_seconds_local(1, move || {
        tick();
        gtk::glib::ControlFlow::Continue
    });

    let keys = field(tr("Układ klawiatury"), "input-keyboard-symbolic", "slate", &keyboard);
    let time = field(tr("Strefa czasowa"), "preferences-system-time-symbolic", "orange", &zone);
    if let Some(inside) = keys.last_child().and_downcast::<gtk::Box>() {
        inside.append(&test);
    }
    if let Some(inside) = time.last_child().and_downcast::<gtk::Box>() {
        inside.append(&clock);
    }
    body.append(&grid(2, [keys.upcast(), time.upcast()]));
    body
}
