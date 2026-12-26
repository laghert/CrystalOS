//! Podsumowanie przed instalacją.

use super::*;

/// Sekcja podsumowania: tytuł, ikona, kolor, strona do poprawek, wiersze.
type Section<'a> = (&'a str, &'a str, &'a str, usize, Vec<(&'a str, String)>);

pub(super) fn summary(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    // Potwierdzenie nad szczegółami, żeby było widoczne bez przewijania.
    body.append(&ui.danger);
    body.append(&ui.confirm);
    body.append(&ui.summary);
    body
}

pub fn fill_summary(ui: &Rc<Ui>) {
    let cfg = ui.cfg.borrow();
    let c = &ui.catalog;
    let names = |ids: &[String], f: &dyn Fn(&str) -> Option<String>| {
        let v: Vec<String> = ids.iter().filter_map(|i| f(i)).collect();
        if v.is_empty() { "brak".into() } else { v.join(", ") }
    };
    let disk = match &cfg.disk {
        Disk::Auto { device, .. } => {
            let size_mb = ui.disk_size_mb.get();
            if size_mb > 0 {
                format!("{device} ({}, cały dysk zostanie skasowany)", human(size_mb))
            } else {
                format!("{device} (cały dysk zostanie skasowany)")
            }
        }
        Disk::Manual { efi, boot, root, home, format_efi, .. } => format!(
            "EFI {efi}{}, /boot {boot} (formatowanie), system {root} (formatowanie){}",
            if *format_efi { " (formatowanie)" } else { "" },
            home.as_ref().map(|h| format!(", dom {}{}", h.device, if h.format { " (formatowanie)" } else { "" })).unwrap_or_default(),
        ),
    };
    let size = estimate(c, &cfg);
    while let Some(child) = ui.summary.first_child() {
        ui.summary.remove(&child);
    }
    let sections: [Section; 3] = [
        ("Dysk", "drive-harddisk-symbolic", "green", 5, vec![
            ("Miejsce instalacji", disk),
            ("Szyfrowanie", if cfg.disk.passphrase().is_some() { "tak, hasło przy każdym starcie".into() } else { "nie (z cudzych rąk dane da się odczytać)".into() }),
            ("Plik wymiany", format!("{} GB", cfg.disk.swap_gb())),
        ]),
        ("Komputer", "computer-symbolic", "blue", 2, vec![
            ("Konto", format!("{} na komputerze {}{}", cfg.user.name, cfg.hostname, if cfg.user.autologin { ", bez logowania" } else { "" })),
            ("Język, klawiatura, strefa", format!("{}, {}, {}", cfg.locale, cfg.keyboard, cfg.timezone)),
        ]),
        ("Programy", "view-app-grid-symbolic", "pink", 6, vec![
            ("Pulpit", c.desktop(&cfg.desktop).map_or("?".into(), |d| d.name.clone())),
            ("Sterowniki NVIDIA", if cfg.nvidia { "tak".into() } else { "nie".into() }),
            ("Zgodność", names(&cfg.compat, &|i| c.compat(i).map(|x| x.name.clone()))),
            ("Aplikacje", names(&cfg.apps, &|i| c.app(i).map(|x| x.name.clone()))),
            ("Rozmiar", format!("około {} do pobrania, {} na dysku", human(size.download), human(size.disk))),
        ]),
    ];
    // Czerwony pasek nad potwierdzeniem: który dysk i że nie ma odwrotu.
    let name = ui.disk_name.borrow();
    let what = match &cfg.disk {
        Disk::Auto { device, .. } if name.is_empty() => format!("Cały dysk {device} zostanie skasowany."),
        Disk::Auto { device, .. } => format!("Cały dysk {name} ({device}) zostanie skasowany."),
        Disk::Manual { boot, root, .. } => format!("Partycje {boot} i {root} (oraz zaznaczone do formatowania) zostaną skasowane."),
    };
    ui.danger.set_label(&format!("⚠  {what} Tego nie da się cofnąć."));
    for (title, icon, colour, page, rows) in sections {
        let (outer, inside) = card(title, icon, colour);
        if let Some(head) = outer.first_child().and_downcast::<gtk::Box>() {
            let change = gtk::Button::builder().label("Zmień").css_classes(["c-change"]).halign(gtk::Align::End).hexpand(true).build();
            change.update_property(&[gtk::accessible::Property::Label(&format!("Zmień: {title}"))]);
            let ui = ui.clone();
            change.connect_clicked(move |_| show(&ui, page));
            head.append(&change);
        }
        for (name, value) in rows {
            let line = row(12);
            line.add_css_class("c-line");
            let key = label(name, "c-note");
            key.set_width_chars(22);
            line.append(&key);
            let v = label(&value, "c-title");
            v.set_hexpand(true);
            v.set_selectable(true);
            line.append(&v);
            inside.append(&line);
        }
        ui.summary.append(&outer);
    }
}
