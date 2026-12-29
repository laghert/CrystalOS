//! Ekran „Pulpit”: lista środowisk i duży podgląd, jak każde wygląda.
//! CrystalDE to prawdziwy zrzut; pozostałe to rysunki ich domyślnego układu.

use crate::i18n::{tr, trf};
use crate::ui::{Ui, refresh_size, say};
use crate::widgets::{choice, column, label, row};
use crate::zywy::Mood;
use gtk::prelude::*;
use gtk::{cairo, gdk, glib};
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

/// Pulpity, których obraz systemu jest publikowany. Instalator kasuje dysk przed pobraniem,
/// więc wybranie innego skończyłoby się pustym dyskiem.
pub const PUBLISHED: [&str; 1] = ["crystalde"];

fn info(id: &str) -> (&'static str, [&'static str; 3]) {
    match id {
        "crystalde" => ("teal", [tr("Pasek z dynamiczną wyspą i dock"), tr("Jedna wyszukiwarka do wszystkiego"), tr("Szklany wygląd, kolorowe przyciski okien")]),
        "gnome" => ("green", [tr("Przegląd okien z „Aktywności”"), tr("Duże, spokojne okna"), tr("Mało ustawień, mało rozpraszaczy")]),
        "kde" => ("blue", [tr("Pasek z menu na dole"), tr("Prawie wszystko da się przestawić"), tr("Znajomy po przesiadce z Windowsa")]),
        _ => ("orange", [tr("Klasyczne menu u góry"), tr("Małe zużycie pamięci"), tr("Dobry na starsze komputery")]),
    }
}

pub fn page(ui: &Rc<Ui>) -> gtk::Box {
    let list = column(8);
    list.set_size_request(270, -1);
    list.set_hexpand(false);
    let previews = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(220).build();
    let mut first: Option<gtk::ToggleButton> = None;
    // Nieopublikowanych pulpitów nie pokazujemy: „Wkrótce” to tylko szum w instalatorze.
    for d in ui.catalog.desktop.iter().filter(|d| PUBLISHED.contains(&d.id.as_str())) {
        let (colour, points) = info(&d.id);
        let ready = PUBLISHED.contains(&d.id.as_str());
        let view = column(8);
        if d.id == "crystalde" {
            view.append(&gallery());
        } else {
            let frame = gtk::Box::builder().css_classes(["c-preview"]).overflow(gtk::Overflow::Hidden).build();
            frame.append(&picture(&d.id));
            view.append(&frame);
            view.append(&label(tr("Schematyczny podgląd"), "c-note"));
            for point in points {
                view.append(&label(&format!("•  {}", tr(point)), "c-subtitle"));
            }
        }
        if !ready {
            view.append(&label(tr("Wkrótce: obraz tego pulpitu nie jest jeszcze publikowany."), "c-badge-warn"));
        }
        previews.add_named(&view, Some(&d.id));

        let note = if ready { tr(&d.summary).to_string() } else { tr("Wkrótce").to_string() };
        let (u, id, name, stack) = (ui.clone(), d.id.clone(), d.name.clone(), previews.clone());
        let tile = choice("video-display-symbolic", colour, &d.name, &note, first.is_none(), first.as_ref(), move |on| {
            if !on {
                return;
            }
            stack.set_visible_child_name(&id);
            u.cfg.borrow_mut().desktop = id.clone();
            refresh_size(&u);
            crate::ui::refresh_next(&u);
            if PUBLISHED.contains(&id.as_str()) {
                say(&u, Mood::Happy, &trf("{name}? Dobry wybór!", &[("name", &name)]));
            } else {
                say(&u, Mood::Think, &trf("{name} jeszcze dojrzewa.", &[("name", &name)]));
            }
        });
        first.get_or_insert_with(|| tile.clone());
        list.append(&tile);
    }
    previews.set_hexpand(true);
    let body = row(14);
    body.append(&list);
    body.append(&previews);
    let outer = column(0);
    outer.append(&body);
    outer
}

/// Prawdziwe zrzuty CrystalDE z opisem tego, co na nich widać.
const SHOTS: [(&[u8], &str, &str); 7] = [
    (include_bytes!("../assets/pulpit/1-pulpit.jpg"), "Pulpit", "Pasek z wyspą na górze, dock na dole, nic nie przeszkadza."),
    (include_bytes!("../assets/pulpit/2-szukaj.jpg"), "Wyszukiwarka", "Aplikacje, okna i obliczenia w jednym polu."),
    (include_bytes!("../assets/pulpit/3-szybkie.jpg"), "Szybkie ustawienia", "Sieć, dźwięk, jasność, nocne światło i tryb gry."),
    (include_bytes!("../assets/pulpit/4-okna.jpg"), "Przegląd okien", "Wszystkie otwarte okna naraz."),
    (include_bytes!("../assets/pulpit/5-ustawienia.jpg"), "Personalizacja", "Motywy, kolory, szkło i tapety w Ustawieniach."),
    (include_bytes!("../assets/pulpit/6-pliki.jpg"), "Pliki", "LFiles: tagi, podgląd i wyszukiwanie w folderach."),
    (include_bytes!("../assets/pulpit/7-sklep.jpg"), "Sklep", "LStore: programy ze wszystkich źródeł przez lpm."),
];

fn shot(bytes: &'static [u8]) -> gtk::Picture {
    let texture = gdk::Texture::from_bytes(&glib::Bytes::from_static(bytes)).expect("wbudowany JPEG");
    let picture = gtk::Picture::for_paintable(&texture);
    picture.set_can_shrink(true);
    picture.set_content_fit(gtk::ContentFit::Cover);
    picture
}

/// Duży podgląd, podpis i miniatury. Zmienia się sam, dopóki ktoś nie kliknie miniatury.
fn gallery() -> gtk::Box {
    let big = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(300).build();
    let title = label(tr(SHOTS[0].1), "c-title");
    let note = label(tr(SHOTS[0].2), "c-note");
    let thumbs = gtk::Box::builder().spacing(6).homogeneous(true).build();
    let mut buttons: Vec<gtk::ToggleButton> = Vec::new();
    let manual = Rc::new(std::cell::Cell::new(false));
    for (i, (bytes, name, about)) in SHOTS.iter().enumerate() {
        let picture = shot(bytes);
        picture.set_size_request(430, 269);
        picture.update_property(&[gtk::accessible::Property::Label(&trf("Zrzut: {name}", &[("name", tr(name))]))]);
        big.add_named(&picture, Some(&i.to_string()));
        let small = shot(bytes);
        small.set_size_request(-1, 40);
        let button = gtk::ToggleButton::builder().child(&small).css_classes(["c-thumb"]).overflow(gtk::Overflow::Hidden).build();
        button.update_property(&[gtk::accessible::Property::Label(tr(name))]);
        button.set_group(buttons.first());
        button.set_active(i == 0);
        let (big, title, note) = (big.clone(), title.clone(), note.clone());
        button.connect_toggled(move |b| {
            if b.is_active() {
                big.set_visible_child_name(&i.to_string());
                title.set_label(tr(name));
                note.set_label(tr(about));
            }
        });
        let click = gtk::GestureClick::new();
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        let manual = manual.clone();
        click.connect_pressed(move |_, _, _, _| manual.set(true));
        button.add_controller(click);
        thumbs.append(&button);
        buttons.push(button);
    }
    let frame = gtk::Box::builder().css_classes(["c-preview"]).overflow(gtk::Overflow::Hidden).build();
    big.set_hexpand(true);
    frame.append(&big);
    let body = column(6);
    body.append(&frame);
    body.append(&title);
    body.append(&note);
    body.append(&thumbs);

    let weak = body.downgrade();
    let mut at = 0;
    glib::timeout_add_local(std::time::Duration::from_secs(4), move || {
        let Some(body) = weak.upgrade() else { return glib::ControlFlow::Break };
        if manual.get() {
            return glib::ControlFlow::Break;
        }
        if body.is_mapped() {
            at = (at + 1) % buttons.len();
            buttons[at].set_active(true);
        }
        glib::ControlFlow::Continue
    });
    body
}

/// Rysunek domyślnego układu pulpitów, których jeszcze nie publikujemy.
fn picture(id: &str) -> gtk::Widget {
    let area = gtk::DrawingArea::new();
    let kind = id.to_string();
    area.set_draw_func(move |_, cr, w, h| {
        // Rysunek ma stałe proporcje 800×500 i skaluje się do ramki.
        cr.scale(f64::from(w) / 800.0, f64::from(h) / 500.0);
        match kind.as_str() {
            "gnome" => gnome(cr),
            "kde" => kde(cr),
            _ => xfce(cr),
        }
    });
    area.set_size_request(430, 269);
    area.set_hexpand(true);
    area.update_property(&[gtk::accessible::Property::Label(tr("Podgląd pulpitu"))]);
    area.upcast()
}

type Rgb = (f64, f64, f64);

fn rgb(cr: &cairo::Context, (r, g, b): Rgb) {
    cr.set_source_rgb(r, g, b);
}

fn round(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64, colour: Rgb) {
    rgb(cr, colour);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, PI * 1.5);
    cr.close_path();
    let _ = cr.fill();
}

fn dot(cr: &cairo::Context, x: f64, y: f64, r: f64, colour: Rgb) {
    rgb(cr, colour);
    cr.arc(x, y, r, 0.0, TAU);
    let _ = cr.fill();
}

fn words(cr: &cairo::Context, x: f64, y: f64, size: f64, text: &str, colour: Rgb) {
    rgb(cr, colour);
    cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
    cr.set_font_size(size);
    cr.move_to(x, y);
    let _ = cr.show_text(text);
}

fn sky(cr: &cairo::Context, top: Rgb, bottom: Rgb) {
    let g = cairo::LinearGradient::new(0.0, 0.0, 800.0, 500.0);
    g.add_color_stop_rgb(0.0, top.0, top.1, top.2);
    g.add_color_stop_rgb(1.0, bottom.0, bottom.1, bottom.2);
    let _ = cr.set_source(&g);
    cr.rectangle(0.0, 0.0, 800.0, 500.0);
    let _ = cr.fill();
}

const APPS: [Rgb; 6] = [(0.95, 0.45, 0.20), (0.21, 0.52, 0.89), (0.20, 0.70, 0.45), (0.56, 0.27, 0.68), (0.90, 0.30, 0.45), (0.95, 0.75, 0.20)];

/// Pasek u góry, przegląd z dwoma oknami i dokiem u dołu.
fn gnome(cr: &cairo::Context) {
    sky(cr, (0.18, 0.24, 0.45), (0.42, 0.22, 0.48));
    round(cr, 0.0, 0.0, 800.0, 30.0, 0.0, (0.05, 0.05, 0.06));
    round(cr, 14.0, 11.0, 40.0, 9.0, 4.5, (0.9, 0.9, 0.92));
    words(cr, 366.0, 20.0, 14.0, tr("Pon 12:00"), (0.95, 0.95, 0.96));
    for x in [736.0, 756.0, 776.0] {
        dot(cr, x, 15.0, 5.0, (0.9, 0.9, 0.92));
    }
    round(cr, 300.0, 46.0, 200.0, 28.0, 14.0, (0.45, 0.40, 0.58));
    words(cr, 330.0, 65.0, 13.0, tr("Szukaj…"), (0.85, 0.83, 0.9));
    for (x, y, w, h) in [(90.0, 110.0, 330.0, 240.0), (450.0, 140.0, 270.0, 210.0)] {
        round(cr, x, y, w, h, 14.0, (0.97, 0.97, 0.98));
        round(cr, x, y, w, 38.0, 14.0, (0.91, 0.91, 0.93));
        dot(cr, x + w - 20.0, y + 19.0, 9.0, (0.80, 0.80, 0.83));
        for i in 0..4 {
            round(cr, x + 20.0, y + 62.0 + f64::from(i) * 32.0, w - 40.0 - f64::from(i % 3) * 40.0, 14.0, 7.0, (0.85, 0.85, 0.88));
        }
    }
    round(cr, 220.0, 408.0, 360.0, 72.0, 24.0, (0.30, 0.24, 0.40));
    for (i, colour) in APPS.into_iter().enumerate() {
        round(cr, 236.0 + i as f64 * 56.0, 420.0, 48.0, 48.0, 13.0, colour);
    }
}

/// Pasek na całą szerokość u dołu i okno z przyciskami po prawej.
fn kde(cr: &cairo::Context) {
    sky(cr, (0.10, 0.36, 0.62), (0.05, 0.12, 0.28));
    rgb(cr, (0.24, 0.56, 0.82));
    cr.move_to(430.0, 0.0);
    cr.line_to(800.0, 0.0);
    cr.line_to(800.0, 330.0);
    cr.close_path();
    let _ = cr.fill();
    round(cr, 150.0, 70.0, 500.0, 320.0, 8.0, (0.94, 0.95, 0.96));
    round(cr, 150.0, 70.0, 500.0, 34.0, 8.0, (0.87, 0.88, 0.90));
    words(cr, 370.0, 92.0, 13.0, "Dolphin", (0.14, 0.15, 0.17));
    for (x, mark) in [(584.0, "–"), (606.0, "□"), (628.0, "×")] {
        words(cr, x, 93.0, 16.0, mark, (0.14, 0.15, 0.17));
    }
    round(cr, 150.0, 104.0, 120.0, 286.0, 0.0, (0.89, 0.90, 0.92));
    for i in 0..6 {
        round(cr, 164.0, 122.0 + f64::from(i) * 30.0, 90.0, 12.0, 4.0, (0.72, 0.74, 0.78));
    }
    for i in 0..8 {
        let (x, y) = (296.0 + f64::from(i % 4) * 86.0, 130.0 + f64::from(i / 4) * 100.0);
        round(cr, x, y + 8.0, 62.0, 46.0, 5.0, (0.24, 0.56, 0.86));
        round(cr, x, y, 28.0, 14.0, 4.0, (0.18, 0.44, 0.72));
        round(cr, x + 6.0, y + 64.0, 50.0, 9.0, 4.0, (0.70, 0.72, 0.76));
    }
    round(cr, 0.0, 452.0, 800.0, 48.0, 0.0, (0.13, 0.14, 0.17));
    dot(cr, 30.0, 476.0, 15.0, (0.11, 0.60, 0.95));
    words(cr, 24.0, 483.0, 18.0, "K", (1.0, 1.0, 1.0));
    for (i, colour) in APPS.into_iter().take(4).enumerate() {
        round(cr, 62.0 + i as f64 * 44.0, 461.0, 30.0, 30.0, 7.0, colour);
    }
    for x in [640.0, 664.0, 688.0] {
        dot(cr, x, 476.0, 6.0, (0.85, 0.86, 0.9));
    }
    words(cr, 720.0, 481.0, 15.0, "12:00", (0.93, 0.94, 0.96));
}

/// Cienki pasek z menu u góry, ikony na pulpicie i mały dok.
fn xfce(cr: &cairo::Context) {
    sky(cr, (0.10, 0.45, 0.55), (0.06, 0.20, 0.33));
    round(cr, 0.0, 0.0, 800.0, 30.0, 0.0, (0.86, 0.86, 0.85));
    dot(cr, 18.0, 15.0, 8.0, (0.16, 0.55, 0.80));
    words(cr, 32.0, 20.0, 14.0, tr("Programy"), (0.15, 0.15, 0.15));
    words(cr, 744.0, 20.0, 14.0, "12:00", (0.15, 0.15, 0.15));
    // Rozwinięte menu to znak rozpoznawczy układu.
    round(cr, 6.0, 30.0, 210.0, 250.0, 4.0, (0.95, 0.95, 0.94));
    for (i, name) in [tr("Uruchom…"), "Terminal", tr("Pliki"), tr("Przeglądarka"), tr("Biuro"), tr("Multimedia"), tr("Ustawienia"), tr("Wyloguj")].iter().enumerate() {
        let y = 44.0 + i as f64 * 29.0;
        round(cr, 16.0, y, 16.0, 16.0, 4.0, APPS[i % 6]);
        words(cr, 42.0, y + 13.0, 13.0, name, (0.15, 0.15, 0.15));
    }
    for (i, name) in [tr("Kosz"), tr("Dom"), tr("Pliki")].iter().enumerate() {
        let y = 56.0 + i as f64 * 78.0;
        round(cr, 724.0, y, 40.0, 40.0, 8.0, APPS[(i + 1) % 6]);
        words(cr, 728.0, y + 58.0, 13.0, name, (1.0, 1.0, 1.0));
    }
    round(cr, 280.0, 444.0, 240.0, 56.0, 8.0, (0.16, 0.18, 0.20));
    for (i, colour) in APPS.into_iter().take(5).enumerate() {
        round(cr, 292.0 + i as f64 * 45.0, 454.0, 36.0, 36.0, 8.0, colour);
    }
}
