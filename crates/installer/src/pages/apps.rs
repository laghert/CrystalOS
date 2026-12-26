//! Wybór aplikacji.

use super::*;

/// Filtr listy: kategoria i „tylko polecane”.
type Filter = Rc<dyn Fn(Option<&str>, bool)>;

/// Jedno zdanie o programie.
fn about(id: &str) -> &'static str {
    match id {
        "firefox" => tr("Otwarta przeglądarka od Mozilli"),
        "brave" => tr("Przeglądarka z blokadą reklam"),
        "chrome" => tr("Przeglądarka od Google"),
        "spotify" => tr("Muzyka i podcasty"),
        "vlc" => tr("Odtwarza prawie każdy plik"),
        "discord" => tr("Czat głosowy dla graczy i nie tylko"),
        "telegram" => tr("Szybki komunikator"),
        "libreoffice" => tr("Dokumenty, arkusze i prezentacje"),
        "gimp" => tr("Obróbka zdjęć"),
        "obs" => tr("Nagrywanie ekranu i streaming"),
        "vscode" => tr("Edytor kodu"),
        "steam" => tr("Sklep i biblioteka gier"),
        _ => "",
    }
}

/// Ikona programu (z motywu WhiteSur, jak w CrystalDE).
fn app_icon(id: &str) -> gtk::Widget {
    macro_rules! png {
        ($($name:literal),*) => {
            match id {
                $($name => Some(include_bytes!(concat!("../../assets/apps/", $name, ".png")).as_slice()),)*
                _ => None,
            }
        };
    }
    let bytes = png!("firefox", "brave", "chrome", "spotify", "vlc", "discord", "telegram", "libreoffice", "gimp", "obs", "vscode", "steam");
    let Some(bytes) = bytes else {
        return tile("application-x-executable-symbolic", "slate").upcast();
    };
    let texture = gtk::gdk::Texture::from_bytes(&gtk::glib::Bytes::from_static(bytes)).expect("wbudowany PNG");
    let image = gtk::Image::from_paintable(Some(&texture));
    image.set_pixel_size(44);
    image.upcast()
}

pub(super) fn apps(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(8);
    let count = label("", "c-section");
    let recount: Rc<dyn Fn()> = {
        let (ui, count) = (ui.clone(), count.clone());
        Rc::new(move || {
            let cfg = ui.cfg.borrow();
            let chosen: Vec<_> = ui.catalog.app.iter().filter(|a| cfg.apps.contains(&a.id)).collect();
            let download: u64 = chosen.iter().map(|a| a.download).sum();
            count.set_label(&if chosen.is_empty() {
                tr("Nic nie wybrano. Zawsze możesz doinstalować w LStore.").to_string()
            } else {
                trf("Wybrane: {count}  •  {size} do pobrania", &[("count", &chosen.len().to_string()), ("size", &size(download))])
            });
        })
    };
    let mut categories: Vec<&str> = Vec::new();
    for a in &ui.catalog.app {
        if !categories.contains(&a.category.as_str()) {
            categories.push(&a.category);
        }
    }
    // Kafel, jego kategoria i czy jest polecany.
    let mut tiles: Vec<(gtk::ToggleButton, String, bool)> = Vec::new();
    for cat in &categories {
        for a in ui.catalog.app.iter().filter(|a| a.category == *cat) {
            let mut note = format!("{}\n{}  •  {}", tr(about(&a.id)), tr(cat), size(a.download));
            if a.recommended {
                note = format!("{note}  •  {}", tr("★ Polecane"));
            }
            let (u, id, name, recount) = (ui.clone(), a.id.clone(), a.name.clone(), recount.clone());
            let on = ui.cfg.borrow().apps.contains(&a.id);
            let tile = choice_with(&app_icon(&a.id), &a.name, &note, on, None, move |on| {
                toggle(&mut u.cfg.borrow_mut().apps, &id, on);
                refresh_size(&u);
                recount();
                if on {
                    say(&u, Mood::Happy, &trf("{name} dopisany do listy!", &[("name", &name)]));
                }
            });
            if let Some(extra) = &a.note {
                tile.set_tooltip_text(Some(tr(extra)));
            }
            tile.set_vexpand(false);
            tile.set_size_request(-1, 68);
            tiles.push((tile, a.category.clone(), a.recommended));
        }
    }
    recount();

    let list = gtk::Grid::builder().row_spacing(12).column_spacing(12).column_homogeneous(true).build();
    let tiles = Rc::new(tiles);
    // Po filtrze kafle układane są od nowa, żeby nie zostały dziury.
    let filter: Filter = {
        let (list, tiles) = (list.clone(), tiles.clone());
        Rc::new(move |category, recommended| {
            while let Some(child) = list.first_child() {
                list.remove(&child);
            }
            let shown = tiles.iter().filter(|t| category.is_none_or(|c| t.1 == c) && (!recommended || t.2));
            for (i, (tile, ..)) in shown.enumerate() {
                list.attach(tile, (i % 2) as i32, (i / 2) as i32, 1, 1);
            }
        })
    };
    let pills = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(6).row_spacing(6).max_children_per_line(8).hexpand(true).build();
    let mut first: Option<gtk::ToggleButton> = None;
    let kinds = [(tr("Wszystkie").to_string(), None, false), (tr("Polecane").to_string(), None, true)];
    for (text, category, recommended) in kinds.into_iter().chain(categories.iter().map(|c| (tr(c).to_string(), Some(c.to_string()), false))) {
        let pill = gtk::ToggleButton::builder().label(&text).css_classes(["c-pill"]).active(first.is_none()).build();
        pill.set_group(first.as_ref());
        first.get_or_insert_with(|| pill.clone());
        let filter = filter.clone();
        pill.connect_toggled(move |b| {
            if b.is_active() {
                filter(category.as_deref(), recommended);
            }
        });
        pills.append(&gtk::FlowBoxChild::builder().child(&pill).focusable(false).build());
    }
    filter(None, false);
    let mark = gtk::Button::builder().label(tr("Zaznacz polecane")).css_classes(["c-button"]).valign(gtk::Align::Center).build();
    let t = tiles.clone();
    mark.connect_clicked(move |_| {
        for (tile, _, recommended) in t.iter() {
            if *recommended {
                tile.set_active(true);
            }
        }
    });
    let top = row(10);
    count.set_hexpand(true);
    top.append(&count);
    top.append(&mark);
    body.append(&pills);
    body.append(&top);
    body.append(&list);
    body
}
