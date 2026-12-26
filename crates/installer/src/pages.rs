//! Zawartość dziewięciu ekranów.

use crate::system;
use crate::ui::{Ui, refresh_size, say, set_error, show};
use crate::widgets::*;
use crate::zywy::Mood;
use adw::prelude::*;
use crystalos_core::config::{Disk, HomePartition};
use crystalos_core::size::{estimate, human};
use crystalos_ui::{Cancel, Event, spawn};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub const LOCALES: [(&str, &str); 4] = [("Polski", "pl_PL.UTF-8"), ("English", "en_US.UTF-8"), ("Deutsch", "de_DE.UTF-8"), ("Українська", "uk_UA.UTF-8")];
pub const LAYOUTS: [(&str, &str); 4] = [("Polski (programisty)", "pl"), ("US", "us"), ("Niemiecki", "de"), ("Ukraiński", "ua")];
const HOME_FS: [&str; 3] = ["btrfs", "ext4", "xfs"];
/// Powitanie w każdym z języków i to, co Aksel mówi po wyborze.
const GREETINGS: [(&str, &str); 4] = [("Cześć!", "Super, mówimy po polsku."), ("Hello!", "Great, English it is!"), ("Hallo!", "Prima, auf Deutsch!"), ("Привіт!", "Чудово, українською!")];
const COLOURS: [&str; 8] = ["blue", "teal", "indigo", "purple", "green", "pink", "orange", "slate"];

type Reload = Rc<RefCell<Option<Rc<dyn Fn()>>>>;
/// Sekcja podsumowania: tytuł, ikona, kolor, wiersze.
type Section<'a> = (&'a str, &'a str, &'a str, Vec<(&'a str, String)>);

pub fn all(ui: &Rc<Ui>) -> [gtk::Widget; 9] {
    [
        scrolled(&region(ui)),
        scrolled(&network(ui)),
        scrolled(&account(ui)),
        scrolled(&desktop(ui)),
        scrolled(&extras(ui)),
        scrolled(&disk(ui)),
        scrolled(&apps(ui)),
        scrolled(&summary(ui)),
        column(0).upcast(),
    ]
}

fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::Widget {
    child.add_css_class("c-page");
    child.set_valign(gtk::Align::Start);
    gtk::ScrolledWindow::builder().child(child).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).hexpand(true).build().upcast()
}

fn region(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(12);
    let mut first: Option<gtk::ToggleButton> = None;
    let mut tiles = Vec::new();
    for (i, ((name, locale), (hello, reply))) in LOCALES.into_iter().zip(GREETINGS).enumerate() {
        let u = ui.clone();
        let tile = choice("preferences-desktop-locale-symbolic", COLOURS[i], hello, name, i == 0, first.as_ref(), move |on| {
            if on {
                u.cfg.borrow_mut().locale = locale.into();
                say(&u, Mood::Happy, reply);
            }
        });
        tile.add_css_class("c-lang");
        first.get_or_insert_with(|| tile.clone());
        tiles.push(tile.upcast());
    }
    body.append(&grid(2, tiles));

    let u = ui.clone();
    let keyboard = dropdown(&LAYOUTS.map(|l| l.0), 0, move |i| u.cfg.borrow_mut().keyboard = LAYOUTS[i].1.into());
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
        field("Układ klawiatury", "input-keyboard-symbolic", "slate", &keyboard).upcast(),
        field("Strefa czasowa", "preferences-system-time-symbolic", "orange", &zone).upcast(),
    ]));
    body
}

fn network(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    let status = label("", "c-title");
    let (top, inside) = card("Stan połączenia", "network-wired-symbolic", "teal");
    inside.append(&status);
    inside.append(&label("Kabel Ethernet łączy się sam. Wi-Fi wybierz z listy.", "c-note"));
    inside.add_css_class("c-pad");
    let list = column(8);
    let refresh = gtk::Button::builder().label("Odśwież listę").css_classes(["c-button"]).halign(gtk::Align::Start).build();
    body.append(&top);
    body.append(&list);
    body.append(&refresh);

    let again: Reload = Rc::default();
    let reload: Rc<dyn Fn()> = {
        let (status, list, live, again, ui) = (status.clone(), list.clone(), ui.live, again.clone(), ui.clone());
        Rc::new(move || {
            let online = system::online();
            status.set_label(if online { "Połączono z internetem" } else { "Brak połączenia" });
            while let Some(child) = list.first_child() {
                list.remove(&child);
            }
            let found = system::wifi_list();
            if found.is_empty() {
                list.append(&label("Nie widać żadnych sieci Wi-Fi.", "c-subtitle"));
            }
            for w in found {
                let note = format!("Sygnał {}%{}{}", w.signal, if w.secured { ", zabezpieczona" } else { "" }, if w.active { ", połączona" } else { "" });
                let button = choice("network-wireless-symbolic", if w.active { "green" } else { "blue" }, &w.ssid, &note, w.active, None, |_| {});
                let (again, status, ui) = (again.clone(), status.clone(), ui.clone());
                button.connect_clicked(move |b| {
                    b.set_active(w.active);
                    if !live {
                        status.set_label("Tryb na sucho: nie zmieniam połączeń");
                        say(&ui, Mood::Listen, "Na sucho tylko udaję, że łączę.");
                        return;
                    }
                    connect_dialog(b, &w.ssid, w.secured, &status, again.borrow().clone());
                });
                list.append(&button);
            }
        })
    };
    again.replace(Some(reload.clone()));
    let r = reload.clone();
    refresh.connect_clicked(move |_| r());
    body.connect_map(move |_| reload());
    body
}

fn connect_dialog(parent: &gtk::ToggleButton, ssid: &str, secured: bool, status: &gtk::Label, reload: Option<Rc<dyn Fn()>>) {
    let password = gtk::PasswordEntry::builder().show_peek_icon(true).activates_default(true).visible(secured).build();
    let dialog = adw::AlertDialog::new(Some("Połączyć z siecią?"), Some(ssid));
    dialog.set_extra_child(Some(&password));
    dialog.add_responses(&[("no", "Anuluj"), ("yes", "Połącz")]);
    dialog.set_default_response(Some("yes"));
    if secured {
        dialog.set_focus(Some(&password));
    }
    let (ssid, status) = (ssid.to_string(), status.clone());
    dialog.connect_response(Some("yes"), move |_, _| {
        status.set_label("Łączenie…");
        let mut argv: Vec<String> = ["nmcli", "--wait", "30"].map(String::from).to_vec();
        if secured {
            argv.push("--ask".into());
        }
        argv.extend(["device", "wifi", "connect"].map(String::from));
        argv.push(ssid.clone());
        // Hasło idzie przez stdin, żeby nie było widać go na liście procesów.
        let stdin = secured.then(|| format!("{}\n", password.text()));
        let rx = spawn(&argv, stdin, &Cancel::default());
        let (status, reload) = (status.clone(), reload.clone());
        gtk::glib::spawn_future_local(async move {
            while let Ok(ev) = rx.recv().await {
                if let Event::Exit(ok) = ev {
                    if let Some(r) = &reload {
                        r();
                    }
                    if !ok {
                        status.set_label("Nie udało się połączyć. Sprawdź hasło.");
                    }
                }
            }
        });
    });
    dialog.present(Some(parent));
}

/// Siła hasła w skali 0–5: długość i różnorodność znaków.
fn strength(password: &str) -> usize {
    let length = password.chars().count();
    if length == 0 {
        return 0;
    }
    let kinds = [
        password.chars().any(char::is_lowercase),
        password.chars().any(char::is_uppercase),
        password.chars().any(char::is_numeric),
        password.chars().any(|c| !c.is_alphanumeric()),
    ]
    .into_iter()
    .filter(|k| *k)
    .count();
    let score = usize::from(length >= 6) + usize::from(length >= 10) + usize::from(length >= 14) + kinds.saturating_sub(1);
    score.clamp(1, 5)
}

const STRENGTH: [&str; 6] = ["", "Bardzo słabe", "Słabe", "Może być", "Mocne", "Jak kryształ!"];

/// Aksel przy haśle: nie patrzy, a przy odsłoniętym zerka jednym okiem.
fn peek(ui: &Ui, shown: bool) {
    if shown {
        say(ui, Mood::Peek, "No dobra, zerknę jednym okiem…");
    } else {
        say(ui, Mood::Cover, "Nie patrzę!");
    }
}

fn account(ui: &Rc<Ui>) -> gtk::Box {
    let user = ui.cfg.borrow().user.clone();
    let body = column(10);

    let full = entry(&user.full_name, "np. Ola Nowak");
    let login = entry(&user.name, "ola");
    let host = entry("crystal", "crystal");
    body.append(&field("Jak masz na imię?", "avatar-default-symbolic", "indigo", &full));
    body.append(&grid(2, [
        field("Nazwa do logowania", "system-users-symbolic", "blue", &login).upcast(),
        field("Nazwa komputera", "computer-symbolic", "slate", &host).upcast(),
    ]));

    let u = ui.clone();
    let password = secret("Wymyśl hasło", move |shown| peek(&u, shown));
    password.set_text(&user.password);
    let again = ui.password2.clone();
    again.set_text(&user.password);
    again.set_visibility(false);
    again.set_input_purpose(gtk::InputPurpose::Password);
    body.append(&grid(2, [
        field("Hasło", "system-lock-screen-symbolic", "purple", &password).upcast(),
        field("Powtórz hasło", "object-select-symbolic", "green", &again).upcast(),
    ]));

    // Pięć części paska i jedno zdanie, co z hasłem.
    let meter = row(5);
    let parts: Vec<gtk::Box> = (0..5).map(|_| gtk::Box::builder().css_classes(["c-part"]).hexpand(true).valign(gtk::Align::Center).build()).collect();
    for part in &parts {
        meter.append(part);
    }
    let verdict = gtk::Label::builder().width_chars(22).xalign(1.0).css_classes(["c-verdict"]).build();
    meter.append(&verdict);
    body.append(&meter);

    let (u1, u2) = (ui.clone(), ui.clone());
    body.append(&grid(2, [
        choice("security-high-symbolic", "orange", "Administrator", "Może zmieniać system", user.admin, None, move |v| u1.cfg.borrow_mut().user.admin = v).upcast(),
        choice("system-shutdown-symbolic", "pink", "Bez logowania", "Start prosto na pulpit", user.autologin, None, move |v| u2.cfg.borrow_mut().user.autologin = v).upcast(),
    ]));

    let u = ui.clone();
    let (p, a) = (password.clone(), again.clone());
    let review: Rc<dyn Fn()> = Rc::new(move || {
        let (first, second) = (p.text(), a.text());
        let score = strength(&first);
        for (i, part) in parts.iter().enumerate() {
            part.set_css_classes(if i >= score {
                &["c-part"]
            } else if score <= 2 {
                &["c-part", "on", "low"]
            } else if score == 3 {
                &["c-part", "on", "mid"]
            } else {
                &["c-part", "on", "high"]
            });
        }
        let (words, class) = if first.is_empty() {
            (String::new(), "")
        } else if second.is_empty() {
            (STRENGTH[score].to_string(), "")
        } else if first == second {
            (format!("{} ✓ pasują", STRENGTH[score]), "ok")
        } else {
            ("Hasła się różnią".to_string(), "bad")
        };
        verdict.set_label(&words);
        verdict.set_css_classes(&["c-verdict", class]);
        u.cfg.borrow_mut().user.password = first.into();
    });
    review();

    let card = |u: &Ui| {
        let cfg = u.cfg.borrow();
        u.zywy.set_card(&cfg.user.full_name, &cfg.user.name);
    };
    card(ui);
    // Nazwa konta podąża za imieniem, dopóki ktoś nie zmieni jej ręcznie.
    let suggested = RefCell::new(user.name.clone());
    let (u, login_field) = (ui.clone(), login.clone());
    full.connect_changed(move |f| {
        u.cfg.borrow_mut().user.full_name = f.text().into();
        if login_field.text() == suggested.borrow().as_str() {
            let new = system::username_from(&f.text());
            suggested.replace(new.clone());
            login_field.set_text(&new);
        }
        card(&u);
    });
    let u = ui.clone();
    login.connect_changed(move |f| {
        u.cfg.borrow_mut().user.name = f.text().into();
        card(&u);
    });
    let u = ui.clone();
    host.connect_changed(move |f| u.cfg.borrow_mut().hostname = f.text().into());

    for field in [&full, &login, &host] {
        let focus = gtk::EventControllerFocus::new();
        let u = ui.clone();
        focus.connect_enter(move |_| {
            if u.page.get() == 2 {
                say(&u, Mood::Card, "Jak masz na imię?");
            }
        });
        field.add_controller(focus);
    }
    for field in [&password, &again] {
        let (review, u, p) = (review.clone(), ui.clone(), password.clone());
        field.connect_changed(move |e| {
            review();
            if u.page.get() != 2 || gtk::prelude::EntryExt::is_visible(e) {
                return;
            }
            // Ocena przychodzi w trakcie pisania, ale Aksel nadal nie patrzy.
            match strength(&p.text()) {
                0 => say(&u, Mood::Cover, "Nie patrzę!"),
                1..=2 => say(&u, Mood::Weak, "Trochę słabe. Dłuższe będzie lepsze."),
                3 => say(&u, Mood::Cover, "Może być. Cyfra albo znak pomoże."),
                _ => say(&u, Mood::Strong, "Mocne jak kryształ!"),
            }
        });
        let focus = gtk::EventControllerFocus::new();
        let (u, e) = (ui.clone(), field.clone());
        focus.connect_enter(move |_| {
            if u.page.get() == 2 {
                peek(&u, gtk::prelude::EntryExt::is_visible(&e));
            }
        });
        field.add_controller(focus);
    }
    // Tylko do zrzutów ekranu w trybie na sucho.
    if !ui.live && std::env::var_os("CRYSTALOS_FOCUS").is_some() {
        let p = password.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_secs(2), move || {
            p.grab_focus();
        });
    }
    body
}

fn mb(download: u64, disk: u64) -> String {
    if download == 0 && disk == 0 {
        return "nic do pobrania".into();
    }
    format!("+{} do pobrania, +{} na dysku", human(download), human(disk))
}

fn desktop(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    let mut first: Option<gtk::ToggleButton> = None;
    let mut tiles = Vec::new();
    for (i, d) in ui.catalog.desktop.iter().enumerate() {
        let (u, id, name) = (ui.clone(), d.id.clone(), d.name.clone());
        let note = format!("{}\n{}", d.summary, mb(d.download, d.disk));
        let tile = choice("video-display-symbolic", COLOURS[(i + 3) % 8], &d.name, &note, i == 0, first.as_ref(), move |on| {
            if on {
                u.cfg.borrow_mut().desktop = id.clone();
                refresh_size(&u);
                say(&u, Mood::Happy, &format!("{name}? Dobry wybór!"));
            }
        });
        first.get_or_insert_with(|| tile.clone());
        tiles.push(tile.upcast());
    }
    body.append(&grid(2, tiles));
    body
}

fn toggle(list: &mut Vec<String>, id: &str, on: bool) {
    list.retain(|x| x != id);
    if on {
        list.push(id.into());
    }
}

fn extras(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    let nvidia = ui.cfg.borrow().nvidia;
    if let Some(drv) = ui.catalog.driver.get("nvidia") {
        let hint = if nvidia { "Wykryto kartę NVIDIA. " } else { "" };
        let u = ui.clone();
        body.append(&label("Sterowniki", "c-section"));
        body.append(&choice("video-display-symbolic", "green", &drv.name, &format!("{hint}{}", mb(drv.download, drv.disk)), nvidia, None, move |on| {
            u.cfg.borrow_mut().nvidia = on;
            refresh_size(&u);
        }));
    }
    body.append(&label("Programy z innych systemów (pobierane po pierwszym uruchomieniu)", "c-section"));
    let mut tiles = Vec::new();
    for (i, c) in ui.catalog.compat.iter().enumerate() {
        let mut note = format!("{}\n{}", c.summary, mb(c.download, c.disk));
        if let Some(w) = &c.warning {
            note = format!("{note}\n⚠ {w}");
        }
        let (u, id) = (ui.clone(), c.id.clone());
        let on = ui.cfg.borrow().compat.contains(&c.id);
        tiles.push(choice("application-x-executable-symbolic", COLOURS[i % 8], &c.name, &note, on, None, move |on| {
            toggle(&mut u.cfg.borrow_mut().compat, &id, on);
            refresh_size(&u);
        }).upcast());
    }
    body.append(&grid(2, tiles));
    body
}

fn apps(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    let mut categories: Vec<&str> = Vec::new();
    for a in &ui.catalog.app {
        if !categories.contains(&a.category.as_str()) {
            categories.push(&a.category);
        }
    }
    for (n, cat) in categories.into_iter().enumerate() {
        body.append(&label(cat, "c-section"));
        let mut tiles = Vec::new();
        for a in ui.catalog.app.iter().filter(|a| a.category == cat) {
            let mut note = mb(a.download, a.disk);
            if a.recommended {
                note = format!("Polecane • {note}");
            }
            if let Some(extra) = &a.note {
                note = format!("{note}\n{extra}");
            }
            let (u, id) = (ui.clone(), a.id.clone());
            let on = ui.cfg.borrow().apps.contains(&a.id);
            tiles.push(choice("application-x-executable-symbolic", COLOURS[n % 8], &a.name, &note, on, None, move |on| {
                toggle(&mut u.cfg.borrow_mut().apps, &id, on);
                refresh_size(&u);
            }).upcast());
        }
        body.append(&grid(2, tiles));
    }
    body
}

/// Stan formularza dysku; z niego składany jest `Disk` przy każdej zmianie.
#[derive(Default)]
struct DiskForm {
    device: String,
    efi: String,
    boot: String,
    root: String,
    home: String,
    format_efi: bool,
    home_fs: usize,
    format_home: bool,
    encrypt: bool,
    passphrase: String,
    swap_gb: u32,
}

fn apply_disk(ui: &Ui, f: &DiskForm, sizes: &[(String, u64)]) {
    let passphrase = f.encrypt.then(|| f.passphrase.clone());
    let size_of = |p: &str| sizes.iter().find(|s| s.0 == p).map_or(0, |s| s.1);
    let disk = if ui.advanced.get() {
        ui.disk_size_mb.set(size_of(&f.root));
        Disk::Manual {
            efi: f.efi.clone(),
            format_efi: f.format_efi,
            boot: f.boot.clone(),
            root: f.root.clone(),
            home: (!f.home.is_empty()).then(|| HomePartition { device: f.home.clone(), filesystem: HOME_FS[f.home_fs].into(), format: f.format_home }),
            passphrase,
            swap_gb: f.swap_gb,
        }
    } else {
        ui.disk_size_mb.set(size_of(&f.device));
        Disk::Auto { device: f.device.clone(), passphrase, swap_gb: f.swap_gb }
    };
    ui.cfg.borrow_mut().disk = disk;
}

/// Rysunek dysku po instalacji: części w proporcjach, z kłódką przy szyfrowaniu.
fn disk_picture(area: &gtk::DrawingArea, ui: Rc<Ui>, form: Rc<RefCell<DiskForm>>) {
    area.set_content_height(58);
    area.set_accessible_role(gtk::AccessibleRole::Presentation);
    area.set_draw_func(move |area, cr, w, h| {
        let (w, h) = (f64::from(w), f64::from(h));
        let f = form.borrow();
        let total = ui.disk_size_mb.get() as f64 / 1024.0;
        let swap = f64::from(f.swap_gb);
        let used = estimate(&ui.catalog, &ui.cfg.borrow()).disk as f64 / 1024.0;
        let parts: [(&str, f64, (f64, f64, f64)); 4] = [
            ("Start", 1.6, (0.40, 0.44, 0.54)),
            ("System", used, (0.21, 0.52, 0.89)),
            ("Wymiana", swap, (0.56, 0.27, 0.68)),
            ("Wolne", (total - used - swap - 1.6).max(0.0), (0.15, 0.62, 0.38)),
        ];
        // Małe części dostają minimalną szerokość, żeby było je widać.
        let weights: Vec<f64> = parts.iter().map(|p| if p.1 <= 0.0 { 0.0 } else { (p.1 / total.max(1.0)).max(0.10) }).collect();
        let sum: f64 = weights.iter().sum::<f64>().max(0.01);
        let font = area.pango_context().font_description().and_then(|d| d.family()).unwrap_or_else(|| "Sans".into());
        cr.select_font_face(&font, gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Bold);
        let mut x = 0.0;
        for ((name, gb, colour), weight) in parts.into_iter().zip(weights) {
            let width = w * weight / sum;
            if width <= 0.0 {
                continue;
            }
            cr.set_source_rgb(colour.0, colour.1, colour.2);
            cr.rectangle(x, 0.0, width - 3.0, h);
            let _ = cr.fill();
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.set_font_size(12.0);
            cr.move_to(x + 9.0, 22.0);
            let _ = cr.show_text(if f.encrypt && name == "System" { "System 🔒" } else { name });
            cr.move_to(x + 9.0, 42.0);
            let _ = cr.show_text(&format!("{gb:.0} GB"));
            x += width;
        }
    });
}

fn disk(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    let form = Rc::new(RefCell::new(DiskForm { swap_gb: 4, ..DiskForm::default() }));
    let sizes: Rc<RefCell<Vec<(String, u64)>>> = Rc::default();
    let picture = gtk::DrawingArea::new();
    disk_picture(&picture, ui.clone(), form.clone());
    let apply: Rc<dyn Fn()> = {
        let (ui, form, sizes, picture) = (ui.clone(), form.clone(), sizes.clone(), picture.clone());
        Rc::new(move || {
            apply_disk(&ui, &form.borrow(), &sizes.borrow());
            picture.queue_draw();
        })
    };

    let simple = column(8);
    let manual = column(8);
    manual.set_visible(false);
    let mode = row(10);
    mode.set_homogeneous(true);
    let (u, a, m, s) = (ui.clone(), apply.clone(), manual.clone(), simple.clone());
    let whole = choice("drive-harddisk-symbolic", "green", "Cały dysk", "Najprościej. Wszystko z dysku zniknie.", true, None, |_| {});
    let by_hand = choice("applications-system-symbolic", "slate", "Ręcznie", "Własne partycje, np. obok Windowsa.", false, Some(&whole), move |v| {
        u.advanced.set(v);
        m.set_visible(v);
        s.set_visible(!v);
        a();
    });
    mode.append(&whole);
    mode.append(&by_hand);
    body.append(&mode);

    let disks_box = column(8);
    simple.append(&disks_box);
    simple.append(&picture);

    manual.append(&label("Utwórz partycje w narzędziu dysków, potem przypisz je tutaj. System wymaga Btrfs; /boot zawsze jest formatowana (ext4).", "c-subtitle"));
    let parts_drop: Vec<gtk::DropDown> = (0..4)
        .map(|i| {
            let (f, a) = (form.clone(), apply.clone());
            let drop = gtk::DropDown::from_strings(&["— nie wybrano —"]);
            drop.add_css_class("c-drop");
            drop.connect_selected_notify(move |r| {
                let path = r.selected_item().and_downcast::<gtk::StringObject>()
                    .map(|o| o.string().split_whitespace().next().unwrap_or("").to_string())
                    .filter(|p| p.starts_with("/dev/"))
                    .unwrap_or_default();
                {
                    let mut f = f.borrow_mut();
                    let field = match i {
                        0 => &mut f.efi,
                        1 => &mut f.boot,
                        2 => &mut f.root,
                        _ => &mut f.home,
                    };
                    *field = path;
                }
                a();
            });
            drop
        })
        .collect();
    let titles = ["EFI (FAT32)", "/boot (min. 1 GB)", "System (Btrfs)", "Katalog domowy (opcjonalnie)"];
    manual.append(&grid(2, parts_drop.iter().zip(titles).map(|(d, t)| field(t, "drive-harddisk-symbolic", "slate", d).upcast())));
    let (f1, a1, f2, a2) = (form.clone(), apply.clone(), form.clone(), apply.clone());
    let (f3, a3) = (form.clone(), apply.clone());
    let home_fs = dropdown(&HOME_FS, 0, move |i| {
        f3.borrow_mut().home_fs = i;
        a3();
    });
    manual.append(&grid(2, [
        choice("edit-clear-all-symbolic", "orange", "Sformatuj EFI", "Wyłączone zachowuje inne systemy", false, None, move |v| {
            f1.borrow_mut().format_efi = v;
            a1();
        }).upcast(),
        choice("edit-clear-all-symbolic", "orange", "Sformatuj katalog domowy", "Kasuje pliki użytkownika", false, None, move |v| {
            f2.borrow_mut().format_home = v;
            a2();
        }).upcast(),
        field("System plików katalogu domowego", "folder-symbolic", "blue", &home_fs).upcast(),
    ]));
    let tools = gtk::Button::builder().label("Otwórz narzędzie dysków").css_classes(["c-button"]).halign(gtk::Align::Start).build();
    manual.append(&tools);
    body.append(&simple);
    body.append(&manual);

    let reload: Rc<dyn Fn()> = {
        let (disks_box, parts_drop, sizes, form, apply, ui) = (disks_box.clone(), parts_drop.clone(), sizes.clone(), form.clone(), apply.clone(), ui.clone());
        Rc::new(move || {
            let disks = system::block_devices("disk");
            let parts = system::block_devices("part");
            *sizes.borrow_mut() = disks.iter().chain(&parts).map(|d| (d.path.clone(), d.size_mb)).collect();
            while let Some(child) = disks_box.first_child() {
                disks_box.remove(&child);
            }
            if disks.is_empty() {
                disks_box.append(&label("Nie widzę żadnego wolnego dysku.", "c-subtitle"));
            }
            form.borrow_mut().device = disks.first().map(|d| d.path.clone()).unwrap_or_default();
            let mut first: Option<gtk::ToggleButton> = None;
            for (i, d) in disks.iter().enumerate() {
                let (f, a, u, path) = (form.clone(), apply.clone(), ui.clone(), d.path.clone());
                // Pełna nazwa dysku: pomyłka kasuje dane, więc nie może być ucięta.
                let tile = choice("drive-harddisk-symbolic", "blue", &d.label, "Cały zostanie skasowany", i == 0, first.as_ref(), move |on| {
                    if on {
                        f.borrow_mut().device = path.clone();
                        a();
                        say(&u, Mood::Measure, "Ten? Zmierzę go jeszcze raz.");
                    }
                });
                first.get_or_insert_with(|| tile.clone());
                disks_box.append(&tile);
            }
            let mut names = vec!["— nie wybrano —"];
            names.extend(parts.iter().map(|d| d.label.as_str()));
            for drop in &parts_drop {
                drop.set_model(Some(&gtk::StringList::new(&names)));
            }
            {
                let mut f = form.borrow_mut();
                f.efi.clear();
                f.boot.clear();
                f.root.clear();
                f.home.clear();
            }
            apply();
        })
    };
    let r = reload.clone();
    tools.connect_clicked(move |_| {
        let rx = spawn(&["gnome-disks".to_string()], None, &Cancel::default());
        let r = r.clone();
        gtk::glib::spawn_future_local(async move {
            while let Ok(ev) = rx.recv().await {
                if matches!(ev, Event::Exit(_)) {
                    r();
                }
            }
        });
    });

    let (f, a, u) = (form.clone(), apply.clone(), ui.clone());
    let pass = secret("Hasło szyfrowania, min. 8 znaków", move |shown| peek(&u, shown));
    let pass_field = field("Hasło szyfrowania", "system-lock-screen-symbolic", "purple", &pass);
    pass_field.set_visible(false);
    pass.connect_changed(move |r| {
        f.borrow_mut().passphrase = r.text().into();
        a();
    });
    let (f, a, p, u) = (form.clone(), apply.clone(), pass_field.clone(), ui.clone());
    let encrypt = choice("changes-prevent-symbolic", "purple", "Zaszyfruj dysk (LUKS)", "Hasło przy każdym uruchomieniu", false, None, move |v| {
        f.borrow_mut().encrypt = v;
        p.set_visible(v);
        a();
        if v {
            say(&u, Mood::Cover, "Zamknę wszystko na klucz.");
        }
    });
    let swap = gtk::SpinButton::with_range(0.0, 64.0, 1.0);
    swap.set_value(4.0);
    swap.add_css_class("c-spin");
    let (f, a) = (form.clone(), apply.clone());
    swap.connect_value_changed(move |r| {
        f.borrow_mut().swap_gb = r.value() as u32;
        a();
    });
    body.append(&grid(2, [encrypt.upcast(), field("Plik wymiany (GB)", "media-playlist-repeat-symbolic", "pink", &swap).upcast()]));
    body.append(&pass_field);

    let mapped = Cell::new(false);
    body.connect_map(move |_| {
        if !mapped.replace(true) {
            reload();
        }
    });
    body
}

fn summary(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    // Potwierdzenie nad szczegółami, żeby było widoczne bez przewijania.
    body.append(&ui.confirm);
    body.append(&ui.summary);
    body
}

pub fn fill_summary(ui: &Ui) {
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
        ("Dysk", "drive-harddisk-symbolic", "green", vec![
            ("Miejsce instalacji", disk),
            ("Szyfrowanie", if cfg.disk.passphrase().is_some() { "tak, hasło przy każdym starcie".into() } else { "nie".into() }),
            ("Plik wymiany", format!("{} GB", cfg.disk.swap_gb())),
        ]),
        ("Komputer", "computer-symbolic", "blue", vec![
            ("Konto", format!("{} na komputerze {}", cfg.user.name, cfg.hostname)),
            ("Język, klawiatura, strefa", format!("{}, {}, {}", cfg.locale, cfg.keyboard, cfg.timezone)),
        ]),
        ("Programy", "view-app-grid-symbolic", "pink", vec![
            ("Pulpit", c.desktop(&cfg.desktop).map_or("?".into(), |d| d.name.clone())),
            ("Sterowniki NVIDIA", if cfg.nvidia { "tak".into() } else { "nie".into() }),
            ("Zgodność", names(&cfg.compat, &|i| c.compat(i).map(|x| x.name.clone()))),
            ("Aplikacje", names(&cfg.apps, &|i| c.app(i).map(|x| x.name.clone()))),
            ("Rozmiar", format!("około {} do pobrania, {} na dysku", human(size.download), human(size.disk))),
        ]),
    ];
    for (title, icon, colour, rows) in sections {
        let (outer, inside) = card(title, icon, colour);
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

pub fn install(ui: &Rc<Ui>) {
    let holder = ui.stack.child_by_name("8").and_downcast::<gtk::Box>().expect("strona instalacji");
    while let Some(child) = holder.first_child() {
        holder.remove(&child);
    }
    holder.add_css_class("c-page");
    holder.set_spacing(12);
    let step = label("Rozpoczynanie…", "c-title");
    let bar = gtk::ProgressBar::builder().css_classes(["c-progress"]).show_text(true).build();
    let log = gtk::TextView::builder().editable(false).monospace(true).wrap_mode(gtk::WrapMode::WordChar).css_classes(["c-log"]).build();
    let scroll = gtk::ScrolledWindow::builder().child(&log).min_content_height(150).vexpand(true).build();
    let details = gtk::Expander::builder().label("Szczegóły").child(&scroll).build();
    let buttons = row(12);
    holder.append(&step);
    holder.append(&bar);
    holder.append(&buttons);
    ui.games.unparent_from_box();
    buttons.append(&ui.games);
    holder.append(&details);

    let write = {
        let log = log.clone();
        move |line: &str| {
            let buffer = log.buffer();
            buffer.insert(&mut buffer.end_iter(), &format!("{line}\n"));
            log.scroll_to_mark(&buffer.create_mark(None, &buffer.end_iter(), false), 0.0, false, 0.0, 1.0);
        }
    };
    let argv: Vec<String> = if ui.live {
        ["sudo", "-n", "/usr/bin/crystal-install-backend", "--execute"].map(String::from).to_vec()
    } else {
        let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("crystal-install-backend")));
        vec![exe.filter(|p| p.exists()).map_or("crystal-install-backend".into(), |p| p.display().to_string())]
    };
    let json = serde_json::to_string(&*ui.cfg.borrow()).expect("serializacja konfiguracji");
    let rx = spawn(&argv, Some(json), &Cancel::default());
    let ui = ui.clone();
    gtk::glib::spawn_future_local(async move {
        let mut failed: Option<String> = None;
        let mut stage = 0;
        while let Ok(ev) = rx.recv().await {
            match ev {
                Event::Line(line) => {
                    let v: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
                    match v["type"].as_str() {
                        Some("step") => {
                            let fraction = v["fraction"].as_f64().unwrap_or(0.0);
                            step.set_label(v["title"].as_str().unwrap_or(""));
                            bar.set_fraction(fraction);
                            // Pobieranie, potem cierpliwe czekanie, potem budowanie wieży.
                            let next = if fraction < 0.35 { 0 } else if fraction < 0.62 { 1 } else { 2 };
                            if next != stage {
                                stage = next;
                                if next == 1 {
                                    say(&ui, Mood::Wait, "Prosimy o cierpliwość. Poczekam z Tobą.");
                                } else {
                                    say(&ui, Mood::Tower, "Układam system, klocek po klocku.");
                                }
                            }
                        }
                        Some("log") => write(v["line"].as_str().unwrap_or("")),
                        Some("error") => failed = v["message"].as_str().map(str::to_string),
                        Some("done") => {}
                        _ => write(&line),
                    }
                }
                Event::Exit(ok) => {
                    if ok {
                        say(&ui, Mood::Happy, "Gotowe! Udało się.");
                        step.set_label(if ui.live { "Gotowe! Wyjmij pendrive i uruchom ponownie." } else { "Tryb na sucho zakończony: nic nie zostało zmienione." });
                        bar.set_fraction(1.0);
                        let b = gtk::Button::builder().label(if ui.live { "Uruchom ponownie" } else { "Zamknij" }).css_classes(["c-button", "go"]).build();
                        let ui = ui.clone();
                        b.connect_clicked(move |_| {
                            if ui.live {
                                let _ = std::process::Command::new("systemctl").arg("reboot").spawn();
                            } else {
                                ui.win.close();
                            }
                        });
                        buttons.append(&b);
                    } else {
                        say(&ui, Mood::Error, "Coś poszło nie tak. Zajrzyj w szczegóły.");
                        let message = failed.take().unwrap_or_else(|| "Nie udało się uruchomić instalatora.".into());
                        step.set_label(&format!("Instalacja przerwana: {message}"));
                        bar.set_fraction(0.0);
                        write(&message);
                        details.set_expanded(true);
                        set_error(&ui, &message);
                        let b = gtk::Button::builder().label("Wróć do podsumowania").css_classes(["c-button"]).build();
                        let ui = ui.clone();
                        b.connect_clicked(move |_| show(&ui, 7));
                        buttons.append(&b);
                    }
                }
            }
        }
    });
}

trait Unparent {
    fn unparent_from_box(&self);
}

impl Unparent for gtk::Button {
    fn unparent_from_box(&self) {
        if let Some(parent) = self.parent().and_downcast::<gtk::Box>() {
            parent.remove(self);
        }
    }
}
