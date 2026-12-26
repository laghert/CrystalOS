//! Wybór aplikacji.

use super::*;

/// Jedno zdanie o programie.
fn about(id: &str) -> &'static str {
    match id {
        "firefox" => "Otwarta przeglądarka od Mozilli",
        "brave" => "Przeglądarka z blokadą reklam",
        "chrome" => "Przeglądarka od Google",
        "spotify" => "Muzyka i podcasty",
        "vlc" => "Odtwarza prawie każdy plik",
        "discord" => "Czat głosowy dla graczy i nie tylko",
        "telegram" => "Szybki komunikator",
        "libreoffice" => "Dokumenty, arkusze i prezentacje",
        "gimp" => "Obróbka zdjęć",
        "obs" => "Nagrywanie ekranu i streaming",
        "vscode" => "Edytor kodu",
        "steam" => "Sklep i biblioteka gier",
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
                "Nic nie wybrano. Zawsze możesz doinstalować w LStore.".to_string()
            } else {
                format!("Wybrane: {}  •  {} do pobrania", chosen.len(), human(download))
            });
        })
    };
    body.append(&count);
    let mut categories: Vec<&str> = Vec::new();
    for a in &ui.catalog.app {
        if !categories.contains(&a.category.as_str()) {
            categories.push(&a.category);
        }
    }
    let mut tiles = Vec::new();
    for cat in categories {
        for a in ui.catalog.app.iter().filter(|a| a.category == cat) {
            let mut note = format!("{}\n{cat}  •  {}", about(&a.id), human(a.download));
            if a.recommended {
                note = format!("{note}  •  ★ Polecane");
            }
            let (u, id, name, recount) = (ui.clone(), a.id.clone(), a.name.clone(), recount.clone());
            let on = ui.cfg.borrow().apps.contains(&a.id);
            let tile = choice_with(&app_icon(&a.id), &a.name, &note, on, None, move |on| {
                toggle(&mut u.cfg.borrow_mut().apps, &id, on);
                refresh_size(&u);
                recount();
                if on {
                    say(&u, Mood::Happy, &format!("{name} dopisany do listy!"));
                }
            });
            if let Some(extra) = &a.note {
                tile.set_tooltip_text(Some(extra));
            }
            tiles.push(tile.upcast());
        }
    }
    recount();
    body.append(&grid(2, tiles));
    body
}
