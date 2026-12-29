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
        if v.is_empty() { tr("brak").into() } else { v.join(", ") }
    };
    let disk = match &cfg.disk {
        Disk::Auto { device, .. } => {
            let size_mb = ui.disk_size_mb.get();
            if size_mb > 0 {
                trf("{device} ({size}, cały dysk zostanie skasowany)", &[("device", device), ("size", &size(size_mb))])
            } else {
                trf("{device} (cały dysk zostanie skasowany)", &[("device", device)])
            }
        }
        Disk::Manual { efi, boot, root, home, format_efi, .. } => {
            let format = tr("(formatowanie)");
            let efi = if *format_efi { format!("{efi} {format}") } else { efi.clone() };
            let mut text = trf("EFI {efi}, /boot {boot}, system {root}", &[("efi", &efi), ("boot", &format!("{boot} {format}")), ("root", &format!("{root} {format}"))]);
            if let Some(h) = home {
                let device = if h.format { format!("{} {format}", h.device) } else { h.device.clone() };
                text = format!("{text}, {}", trf("dom {device}", &[("device", &device)]));
            }
            text
        }
    };
    let estimated = estimate(c, &cfg);
    while let Some(child) = ui.summary.first_child() {
        ui.summary.remove(&child);
    }
    let sections: [Section; 3] = [
        (tr("Dysk"), "drive-harddisk-symbolic", "green", 5, vec![
            (tr("Miejsce instalacji"), disk),
            (tr("Szyfrowanie"), if cfg.disk.passphrase().is_some() { tr("tak, hasło przy każdym starcie").into() } else { tr("nie (z cudzych rąk dane da się odczytać)").into() }),
            (tr("Plik wymiany"), format!("{} GB", cfg.disk.swap_gb())),
            (tr("Twoje pliki"), match &cfg.transfer {
                None => tr("nie przenoszę").into(),
                Some(t) => match t.stash.as_ref().filter(|_| t.stashed(&cfg.disk).next().is_some()) {
                    Some(s) => trf("{size}, przez kopię na {usb}", &[("size", &size(t.megabytes())), ("usb", &s.partition)]),
                    None => size(t.megabytes()),
                },
            }),
        ]),
        (tr("Komputer"), "computer-symbolic", "blue", 2, vec![
            (tr("Konto"), format!("{}{}", trf("{user} na komputerze {host}", &[("user", &cfg.user.name), ("host", &cfg.hostname)]), if cfg.user.autologin { tr(", bez logowania") } else { "" })),
            (tr("Język, klawiatura, strefa"), format!("{}, {}, {}", cfg.locale, cfg.keyboard, cfg.timezone)),
        ]),
        (tr("Programy"), "view-app-grid-symbolic", "pink", 6, vec![
            (tr("Pulpit"), c.desktop(&cfg.desktop).map_or("?".into(), |d| d.name.clone())),
            (tr("Sterowniki NVIDIA"), if cfg.nvidia { tr("tak").into() } else { tr("nie").into() }),
            (tr("Zgodność"), names(&cfg.compat, &|i| c.compat(i).map(|x| tr(&x.name).to_string()))),
            (tr("Aplikacje"), names(&cfg.apps, &|i| c.app(i).map(|x| x.name.clone()))),
            (tr("Rozmiar"), trf("około {down} do pobrania, {disk} na dysku", &[("down", &size(estimated.download)), ("disk", &size(estimated.disk))])),
        ]),
    ];
    // Czerwony pasek nad potwierdzeniem: który dysk i że nie ma odwrotu.
    let name = ui.disk_name.borrow();
    let what = match &cfg.disk {
        Disk::Auto { device, .. } if name.is_empty() => trf("Cały dysk {device} zostanie skasowany.", &[("device", device)]),
        Disk::Auto { device, .. } => trf("Cały dysk {name} ({device}) zostanie skasowany.", &[("name", &name), ("device", device)]),
        Disk::Manual { boot, root, .. } => trf("Partycje {boot} i {root} (oraz zaznaczone do formatowania) zostaną skasowane.", &[("boot", boot), ("root", root)]),
    };
    ui.danger.set_label(&trf("⚠  {what} Tego nie da się cofnąć.", &[("what", &what)]));
    for (title, icon, colour, page, rows) in sections {
        let (outer, inside) = card(tr(title), icon, colour);
        if let Some(head) = outer.first_child().and_downcast::<gtk::Box>() {
            let inside_button = row(5);
            inside_button.append(&gtk::Image::from_icon_name("document-edit-symbolic"));
            inside_button.append(&gtk::Label::new(Some(tr("Zmień"))));
            let change = gtk::Button::builder().child(&inside_button).css_classes(["c-change"]).halign(gtk::Align::End).valign(gtk::Align::Center).hexpand(true).build();
            change.update_property(&[gtk::accessible::Property::Label(&trf("Zmień: {title}", &[("title", tr(title))]))]);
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
