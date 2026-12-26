//! Zawartość dziewięciu ekranów.

use crate::rysunki;
use crate::system;
use crate::theme::Theme;
use crate::ui::{Ui, refresh_size, say, set_error, show};
use crate::widgets::*;
use crate::zywy::Mood;
use adw::prelude::*;
use gtk::{gdk, glib};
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
const COLOURS: [&str; 4] = ["blue", "teal", "indigo", "purple"];

type Reload = Rc<RefCell<Option<Rc<dyn Fn()>>>>;
/// Sekcja podsumowania: tytuł, ikona, kolor, wiersze.
type Section<'a> = (&'a str, &'a str, &'a str, Vec<(&'a str, String)>);

pub fn all(ui: &Rc<Ui>) -> [gtk::Widget; 9] {
    [
        scrolled(&region(ui)),
        scrolled(&network(ui)),
        scrolled(&account(ui)),
        scrolled(&crate::desktop::page(ui)),
        scrolled(&extras(ui)),
        scrolled(&disk(ui)),
        scrolled(&apps(ui)),
        scrolled(&summary(ui)),
        column(0).upcast(),
    ]
}

fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::Widget {
    child.add_css_class("c-page");
    child.set_valign(gtk::Align::Fill);
    child.set_vexpand(true);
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
    let refresh = gtk::Button::builder().label("Odśwież listę").css_classes(["c-button"]).halign(gtk::Align::End).hexpand(true).build();
    body.append(&top);
    // Lista sieci w karcie, która bierze cały środek ekranu.
    let (networks, inside) = card("Sieci Wi-Fi", "network-wireless-symbolic", "indigo");
    inside.add_css_class("c-pad");
    inside.set_vexpand(true);
    if let Some(head) = networks.first_child().and_downcast::<gtk::Box>() {
        head.append(&refresh);
    }
    list.set_vexpand(true);
    let scroll = gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).min_content_height(90).build();
    inside.append(&scroll);
    networks.set_vexpand(true);
    body.append(&networks);
    // Pomoc dla kogoś, kto pierwszy raz podłącza komputer; wypełnia resztę ekranu.
    let help = |title: &str, icon: &str, colour: &str, steps: [&str; 3]| {
        let (help, inside) = card(title, icon, colour);
        inside.add_css_class("c-pad");
        inside.set_spacing(6);
        for (i, step) in steps.iter().enumerate() {
            inside.append(&label(&format!("{}.  {step}", i + 1), "c-point"));
        }
        help.upcast::<gtk::Widget>()
    };
    let guides = grid(2, [
        help("Kablem", "network-wired-symbolic", "blue", ["Włóż kabel do komputera i routera.", "Odczekaj kilka sekund.", "Kliknij „Odśwież listę”."]),
        help("Przez Wi-Fi", "network-wireless-symbolic", "purple", ["Wybierz swoją sieć z listy.", "Wpisz hasło z naklejki na routerze.", "Poczekaj na napis „Połączono”."]),
    ]);
    body.append(&guides);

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
                let empty = column(6);
                empty.set_valign(gtk::Align::Center);
                empty.set_vexpand(true);
                let icon = gtk::Image::from_icon_name("network-wireless-offline-symbolic");
                icon.set_pixel_size(56);
                empty.append(&icon);
                for (text, class) in [("Nie widać żadnych sieci Wi-Fi", "c-title"), ("Jeśli masz kabel, nic więcej nie trzeba.", "c-note")] {
                    let l = label(text, class);
                    l.set_xalign(0.5);
                    empty.append(&l);
                }
                list.append(&empty);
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

    // Co poprawia hasło: ptaszki zapalają się w trakcie pisania.
    let needs: Vec<gtk::Label> = ["8 znaków", "wielka litera", "cyfra", "znak specjalny"]
        .iter()
        .map(|t| gtk::Label::builder().label(format!("○  {t}")).hexpand(true).css_classes(["c-need"]).build())
        .collect();
    let checks = row(8);
    for need in &needs {
        checks.append(need);
    }
    body.append(&checks);

    let (u1, u2) = (ui.clone(), ui.clone());
    let admin = choice("security-high-symbolic", "orange", "Administrator", "Może zmieniać system", user.admin, None, move |v| u1.cfg.borrow_mut().user.admin = v);
    let autologin = choice("system-shutdown-symbolic", "pink", "Bez logowania", "Start prosto na pulpit", user.autologin, None, move |v| u2.cfg.borrow_mut().user.autologin = v);
    admin.set_vexpand(false);
    autologin.set_vexpand(false);
    body.append(&grid(2, [admin.upcast(), autologin.upcast()]));

    // Podgląd ekranu logowania z wpisanym imieniem; bierze całą resztę miejsca.
    let wall = gdk::Texture::from_bytes(&glib::Bytes::from_static(include_bytes!("../assets/pulpit/1-pulpit.jpg"))).expect("wbudowany JPEG");
    let back = gtk::Picture::for_paintable(&wall);
    back.set_content_fit(gtk::ContentFit::Cover);
    back.set_can_shrink(true);
    let who = row(12);
    who.set_halign(gtk::Align::Center);
    who.set_valign(gtk::Align::Center);
    who.add_css_class("c-greeter");
    let initial = gtk::Label::builder().css_classes(["c-avatar"]).valign(gtk::Align::Center).build();
    let shown = gtk::Label::builder().xalign(0.0).css_classes(["c-greeter-name"]).build();
    let names = column(0);
    names.append(&shown);
    names.append(&label("Tak przywita Cię ekran logowania", "c-greeter-note"));
    who.append(&initial);
    who.append(&names);
    let greeter = gtk::Overlay::builder().child(&back).overflow(gtk::Overflow::Hidden).css_classes(["c-preview"]).vexpand(true).build();
    greeter.set_size_request(-1, 80);
    greeter.add_overlay(&who);
    body.append(&greeter);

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
        let met = [
            first.chars().count() >= 8,
            first.chars().any(char::is_uppercase),
            first.chars().any(char::is_numeric),
            first.chars().any(|c| !c.is_alphanumeric()),
        ];
        for ((need, ok), text) in needs.iter().zip(met).zip(["8 znaków", "wielka litera", "cyfra", "znak specjalny"]) {
            need.set_label(&format!("{}  {text}", if ok { "✓" } else { "○" }));
            need.set_css_classes(if ok { &["c-need", "ok"] } else { &["c-need"] });
        }
        u.cfg.borrow_mut().user.password = first.into();
    });
    review();

    let card = move |u: &Ui| {
        let cfg = u.cfg.borrow();
        u.zywy.set_card(&cfg.user.full_name, &cfg.user.name);
        let name = if cfg.user.full_name.trim().is_empty() { "Twoje imię" } else { cfg.user.full_name.trim() };
        shown.set_label(name);
        initial.set_label(&name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default());
    };
    let card = Rc::new(card);
    card(ui);
    // Nazwa konta podąża za imieniem, dopóki ktoś nie zmieni jej ręcznie.
    let suggested = RefCell::new(user.name.clone());
    let (u, login_field, card2) = (ui.clone(), login.clone(), card.clone());
    full.connect_changed(move |f| {
        u.cfg.borrow_mut().user.full_name = f.text().into();
        if login_field.text() == suggested.borrow().as_str() {
            let new = system::username_from(&f.text());
            suggested.replace(new.clone());
            login_field.set_text(&new);
        }
        card2(&u);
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

fn toggle(list: &mut Vec<String>, id: &str, on: bool) {
    list.retain(|x| x != id);
    if on {
        list.push(id.into());
    }
}

/// Znaczek i kolor formatu programu z innego systemu.
fn format_of(id: &str) -> (&'static str, &'static str) {
    match id {
        "deb" => (".deb", "pink"),
        "rpm" => (".rpm", "orange"),
        "aur" => ("AUR", "blue"),
        "appimage" => ("App\nImage", "purple"),
        _ => (".exe", "teal"),
    }
}

fn extras(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    let nvidia = ui.cfg.borrow().nvidia;

    // To, co działa bez żadnego wyboru.
    let (built, inside) = card("Już w systemie, nic nie musisz robić", "object-select-symbolic", "green");
    inside.add_css_class("c-pad");
    let chips = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(8).row_spacing(6).max_children_per_line(4).min_children_per_line(4).homogeneous(true).build();
    for (icon, text) in [("network-wireless-symbolic", "Wi-Fi i Broadcom"), ("video-x-generic-symbolic", "Kodeki"), ("video-display-symbolic", "AMD i Intel"), ("software-update-available-symbolic", "Aktualizacje")] {
        let chip = row(8);
        chip.add_css_class("c-chip");
        chip.append(&gtk::Image::from_icon_name(icon));
        chip.append(&label(text, "c-note"));
        chips.append(&gtk::FlowBoxChild::builder().child(&chip).focusable(false).build());
    }
    inside.append(&chips);
    body.append(&built);

    if let Some(drv) = ui.catalog.driver.get("nvidia") {
        let note = if nvidia {
            format!("Wykryto kartę NVIDIA, więc zaznaczone. {}", mb(drv.download, drv.disk))
        } else {
            format!("Nie wykryto karty GTX 16xx ani RTX. Zaznacz tylko, jeśli ją masz. {}", mb(drv.download, drv.disk))
        };
        let u = ui.clone();
        let card = choice_with(&badge("NVIDIA", "green"), &drv.name, &note, nvidia, None, move |on| {
            u.cfg.borrow_mut().nvidia = on;
            refresh_size(&u);
            if on {
                say(&u, Mood::Strong, "Pełna moc dla Twojej karty!");
            }
        });
        card.set_vexpand(false);
        body.append(&card);
    }
    body.append(&label("Programy z innych systemów (otworzysz je w Amethyst)", "c-section"));
    let mut tiles = Vec::new();
    for c in &ui.catalog.compat {
        // Krótko, żeby wszystko mieściło się bez przewijania; pełne ostrzeżenie w dymku.
        let warn = if c.warning.is_some() { "  ⚠" } else { "" };
        let size = if c.download == 0 { "0 MB".to_string() } else { human(c.download) };
        let (name, short) = match c.id.as_str() {
            "deb" => ("Pliki .deb", "Z Debiana"),
            "rpm" => ("Pliki .rpm", "Z Fedory"),
            "aur" => ("AUR", "Z Arch Linux"),
            "appimage" => ("AppImage", "Jeden plik"),
            _ => ("Pliki .exe", "Z Windowsa"),
        };
        let note = format!("{short}\n{size}{warn}");
        let (u, id) = (ui.clone(), c.id.clone());
        let on = ui.cfg.borrow().compat.contains(&c.id);
        let (text, colour) = format_of(&c.id);
        let tile = choice_with(&badge(text, colour), name, &note, on, None, move |on| {
            toggle(&mut u.cfg.borrow_mut().compat, &id, on);
            refresh_size(&u);
        });
        let tip = [Some(c.summary.as_str()), c.warning.as_deref()].into_iter().flatten().collect::<Vec<_>>().join("\n");
        tile.set_tooltip_text(Some(&tip));
        tiles.push(tile.upcast());
    }
    body.append(&grid(3, tiles));
    body
}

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
                $($name => Some(include_bytes!(concat!("../assets/apps/", $name, ".png")).as_slice()),)*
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

fn apps(ui: &Rc<Ui>) -> gtk::Box {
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

/// Części dysku po instalacji: nazwa i rozmiar w GB.
fn layout(ui: &Ui, swap: u32) -> [(&'static str, f64, ()); 4] {
    let total = ui.disk_size_mb.get() as f64 / 1024.0;
    let swap = f64::from(swap);
    let used = estimate(&ui.catalog, &ui.cfg.borrow()).disk as f64 / 1024.0;
    [
        ("Rozruch", 3.0, ()),
        ("System i programy", used, ()),
        ("Pamięć wymiany", swap, ()),
        ("Wolne na pliki", (total - used - swap - 3.0).max(0.0), ()),
    ]
}

/// „Tak będzie wyglądał dysk”: wykres w stylu motywu i legenda z rozmiarami.
fn disk_picture(ui: &Rc<Ui>, form: &Rc<RefCell<DiskForm>>) -> (gtk::Box, Rc<dyn Fn()>) {
    let area = gtk::DrawingArea::builder().content_width(260).content_height(190).vexpand(true).halign(gtk::Align::Center).build();
    area.set_accessible_role(gtk::AccessibleRole::Presentation);
    let (u, f) = (ui.clone(), form.clone());
    area.set_draw_func(move |area, cr, w, h| {
        let parts = layout(&u, f.borrow().swap_gb).map(|p| p.1);
        // W środku pierścienia bez części dziesiętnych, żeby liczba się mieściła.
        let total = format!("{} GB", u.disk_size_mb.get() / 1024);
        let font = area.pango_context().font_description().and_then(|d| d.family()).map_or_else(|| "Sans".to_string(), |s| s.to_string());
        let font = font.split(',').next().unwrap_or("Sans").to_string();
        rysunki::chart(cr, u.theme.get(), f64::from(w), f64::from(h), &parts, (&total, "cały dysk"), &font);
    });
    let legend = column(6);
    let lines: Vec<(gtk::Label, gtk::DrawingArea)> = (0..4).map(|i| {
        let line = row(9);
        let swatch = gtk::DrawingArea::builder().content_width(14).content_height(14).valign(gtk::Align::Center).build();
        let u = ui.clone();
        swatch.set_draw_func(move |_, cr, w, h| {
            let c = rysunki::palette(u.theme.get())[i];
            cr.set_source_rgb(c.0, c.1, c.2);
            cr.rectangle(0.0, 0.0, f64::from(w), f64::from(h));
            let _ = cr.fill_preserve();
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.45);
            cr.set_line_width(2.0);
            let _ = cr.stroke();
        });
        let name = label(layout(ui, 4)[i].0, "c-legend");
        name.set_hexpand(true);
        let size = label("", "c-title");
        size.set_wrap(false);
        line.append(&swatch);
        line.append(&name);
        line.append(&size);
        legend.append(&line);
        (size, swatch)
    }).collect();
    let body = column(12);
    body.append(&area);
    body.append(&legend);
    let (u, f) = (ui.clone(), form.clone());
    let refresh: Rc<dyn Fn()> = Rc::new(move || {
        for ((size, swatch), (_, gb, _)) in lines.iter().zip(layout(&u, f.borrow().swap_gb)) {
            size.set_label(&format!("{gb:.0} GB"));
            swatch.queue_draw();
        }
        area.queue_draw();
    });
    (body, refresh)
}

/// Ikona dysku z zestawu Chicago95, powiększona bez wygładzania.
fn icon_drive(cr: &gtk::cairo::Context, medium: &str) {
    let bytes: &'static [u8] = match medium {
        "USB" => include_bytes!("../assets/win98/drive-harddisk-usb.png"),
        "NVMe" | "SSD" => include_bytes!("../assets/win98/drive-harddisk-solidstate.png"),
        _ => include_bytes!("../assets/win98/drive-harddisk.png"),
    };
    let texture = gtk::gdk::Texture::from_bytes(&gtk::glib::Bytes::from_static(bytes)).expect("wbudowany PNG");
    let (w, h) = (texture.width(), texture.height());
    let Ok(mut surface) = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, w, h) else { return };
    let stride = surface.stride() as usize;
    if let Ok(mut data) = surface.data() {
        texture.download(&mut data, stride);
    }
    cr.scale(48.0 / f64::from(w), 48.0 / f64::from(h));
    if cr.set_source_surface(&surface, 4.0, 4.0).is_ok() {
        cr.source().set_filter(gtk::cairo::Filter::Nearest);
        let _ = cr.paint();
    }
}

/// Rysunek nośnika na karcie dysku.
fn drive_art(ui: &Rc<Ui>, medium: &'static str) -> gtk::DrawingArea {
    let art = gtk::DrawingArea::builder().content_width(56).content_height(56).valign(gtk::Align::Center).build();
    art.set_accessible_role(gtk::AccessibleRole::Presentation);
    let u = ui.clone();
    art.set_draw_func(move |_, cr, _, _| {
        if u.theme.get() == Theme::Win9x {
            icon_drive(cr, medium);
        } else {
            rysunki::drive(cr, u.theme.get(), medium);
        }
    });
    art
}

/// Wiersz trybu ręcznego: co to za partycja, lista i ewentualne formatowanie.
fn role(title: &str, hint: &str, drop: &gtk::DropDown, extra: Option<&gtk::Widget>) -> gtk::Box {
    let line = row(12);
    line.add_css_class("c-line");
    let texts = column(1);
    texts.set_size_request(230, -1);
    texts.append(&label(title, "c-title"));
    texts.append(&label(hint, "c-note"));
    line.append(&texts);
    drop.set_hexpand(true);
    drop.set_valign(gtk::Align::Center);
    drop.update_property(&[gtk::accessible::Property::Label(title)]);
    line.append(drop);
    if let Some(e) = extra {
        line.append(e);
    }
    line
}

fn disk(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    let form = Rc::new(RefCell::new(DiskForm { swap_gb: 4, ..DiskForm::default() }));
    let sizes: Rc<RefCell<Vec<(String, u64)>>> = Rc::default();
    let (picture, redraw) = disk_picture(ui, &form);
    let warning = label("", "c-badge-warn");
    let apply: Rc<dyn Fn()> = {
        let (ui, form, sizes, redraw) = (ui.clone(), form.clone(), sizes.clone(), redraw.clone());
        let warning = warning.clone();
        Rc::new(move || {
            apply_disk(&ui, &form.borrow(), &sizes.borrow());
            let device = form.borrow().device.clone();
            warning.set_label(&format!("⚠  Wszystko z dysku {device} zostanie skasowane. Sprawdź, czy to ten."));
            warning.set_visible(!device.is_empty());
            redraw();
        })
    };

    let simple = column(10);
    let manual = column(10);
    manual.set_visible(false);

    // --- Krok pierwszy: jak instalować (jak w Ubuntu: dwie odpowiedzi i nic więcej) ---
    let option = |title: &str, note: &str, points: [&str; 2], parts: &[(&str, &str, bool)]| {
        let texts = column(3);
        texts.set_valign(gtk::Align::Center);
        texts.set_hexpand(true);
        texts.set_margin_start(10);
        texts.append(&label(title, "c-option-title"));
        texts.append(&label(note, "c-option-note"));
        for point in points {
            texts.append(&label(&format!("•  {point}"), "c-point"));
        }
        // Pasek dysku: co na nim będzie. Szerokie części rosną razem z kartą.
        let bar = row(2);
        bar.add_css_class("c-bar");
        bar.set_margin_top(8);
        for (text, colour, wide) in parts {
            let part = gtk::Label::builder().label(*text).hexpand(*wide).css_classes(["c-seg", colour]).build();
            bar.append(&part);
        }
        texts.append(&bar);
        let button = gtk::CheckButton::builder().child(&texts).css_classes(["c-option"]).build();
        button.update_property(&[gtk::accessible::Property::Label(title)]);
        button
    };
    let whole = option("Wyczyść dysk i zainstaluj CrystalOS", "Zacznij od zera na wybranym dysku. Zalecane.", ["Z wybranego dysku znikną wszystkie pliki", "Pozostałe dyski zostają nietknięte"], &[("Rozruch", "slate", false), ("CrystalOS i Twoje pliki", "blue", true)]);
    let by_hand = option("Instalacja ręczna", "Dla zaawansowanych, np. obok Windowsa.", ["Sam wskazujesz partycje: EFI, /boot i Btrfs", "Inne systemy mogą zostać"], &[("Windows", "slate", true), ("CrystalOS", "blue", true), ("Dane", "green", true)]);
    by_hand.set_group(Some(&whole));
    whole.set_active(true);

    let advanced = gtk::Button::builder().label("Funkcje zaawansowane…").css_classes(["c-button"]).build();
    let chosen = label("Nic nie wybrano", "c-option-note");
    chosen.set_valign(gtk::Align::Center);
    let advanced_row = row(14);
    advanced_row.set_margin_start(34);
    advanced_row.append(&advanced);
    advanced_row.append(&chosen);
    let revealer = gtk::Revealer::builder().transition_duration(180).build();
    let r = revealer.clone();
    advanced.connect_clicked(move |_| r.set_reveal_child(!r.reveals_child()));

    let answers = column(10);
    answers.set_hexpand(true);
    answers.set_valign(gtk::Align::Fill);
    whole.set_vexpand(true);
    by_hand.set_vexpand(true);
    answers.append(&whole);
    answers.append(&advanced_row);
    answers.append(&revealer);
    answers.append(&by_hand);

    let art = ui.disk_art.clone();
    art.set_content_width(280);
    art.set_content_height(260);
    art.set_valign(gtk::Align::Center);
    art.set_accessible_role(gtk::AccessibleRole::Presentation);
    let u = ui.clone();
    art.set_draw_func(move |_, cr, w, h| rysunki::install_art(cr, u.theme.get(), f64::from(w), f64::from(h)));
    let how = row(24);
    how.append(&art);
    how.append(&answers);

    let (u, a, m, s) = (ui.clone(), apply.clone(), manual.clone(), simple.clone());
    by_hand.connect_toggled(move |b| {
        let manual_mode = b.is_active();
        u.advanced.set(manual_mode);
        m.set_visible(manual_mode);
        s.set_visible(!manual_mode);
        a();
    });

    // --- Cały dysk: po lewej wybór, po prawej skutek ---
    let left = column(8);
    left.set_hexpand(true);
    let disks_box = column(4);
    disks_box.add_css_class("c-list");
    left.append(&disks_box);
    let after = column(10);
    after.add_css_class("c-panel");
    after.set_size_request(330, -1);
    after.set_hexpand(false);
    after.set_valign(gtk::Align::Fill);
    after.set_vexpand(true);
    after.set_visible(false);
    after.append(&label("Po instalacji", "c-section"));
    after.append(&picture);
    let columns = row(16);
    columns.append(&left);
    columns.append(&after);
    columns.set_vexpand(true);
    simple.set_vexpand(true);
    simple.append(&columns);
    simple.append(&warning);

    // --- Ręcznie ---
    let (first_step, inside) = card("Krok 1: przygotuj partycje", "applications-system-symbolic", "slate");
    inside.add_css_class("c-pad");
    inside.set_spacing(8);
    inside.append(&label("Zmniejsz albo utwórz partycje w narzędziu dysków. Gdy je zamkniesz, lista poniżej się odświeży.", "c-note"));
    let tools = gtk::Button::builder().label("Otwórz narzędzie dysków").css_classes(["c-button"]).halign(gtk::Align::Start).build();
    inside.append(&tools);
    manual.append(&first_step);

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
    let format_box = |title: &str, set: Box<dyn Fn(bool)>| {
        let check = gtk::CheckButton::builder().label(title).valign(gtk::Align::Center).build();
        check.connect_toggled(move |c| set(c.is_active()));
        check.upcast::<gtk::Widget>()
    };
    let (f, a) = (form.clone(), apply.clone());
    let efi_format = format_box("Sformatuj", Box::new(move |v| {
        f.borrow_mut().format_efi = v;
        a();
    }));
    efi_format.set_tooltip_text(Some("Bez zaznaczenia inne systemy zostają"));
    let home_extra = row(8);
    let (f, a) = (form.clone(), apply.clone());
    let home_fs = dropdown(&HOME_FS, 0, move |i| {
        f.borrow_mut().home_fs = i;
        a();
    });
    home_fs.set_hexpand(false);
    let (f, a) = (form.clone(), apply.clone());
    home_extra.append(&home_fs);
    home_extra.append(&format_box("Sformatuj", Box::new(move |v| {
        f.borrow_mut().format_home = v;
        a();
    })));
    let (second_step, inside) = card("Krok 2: wskaż, do czego służy która", "view-list-symbolic", "blue");
    inside.append(&role("Rozruch (EFI)", "FAT32, zwykle ok. 500 MB", &parts_drop[0], Some(&efi_format)));
    inside.append(&role("/boot", "Min. 1 GB. Zostanie sformatowana", &parts_drop[1], None));
    inside.append(&role("System", "Btrfs. Zostanie sformatowana", &parts_drop[2], None));
    inside.append(&role("Twoje pliki", "Opcjonalnie, osobna partycja", &parts_drop[3], Some(home_extra.upcast_ref())));
    manual.append(&second_step);

    // --- Funkcje zaawansowane: szyfrowanie i pamięć wymiany ---
    let extras = column(8);
    extras.add_css_class("c-extras");
    let (f, a, u) = (form.clone(), apply.clone(), ui.clone());
    let pass = secret("Hasło szyfrowania, min. 8 znaków", move |shown| peek(&u, shown));
    let pass_field = field("Hasło szyfrowania", "system-lock-screen-symbolic", "purple", &pass);
    pass_field.set_visible(false);
    let (f2, a2) = (f.clone(), a.clone());
    pass.connect_changed(move |r| {
        f2.borrow_mut().passphrase = r.text().into();
        a2();
    });
    let encrypt = gtk::CheckButton::builder().label("Zaszyfruj dysk (hasło przy każdym uruchomieniu)").build();
    let swap = gtk::SpinButton::with_range(0.0, 64.0, 1.0);
    swap.set_value(4.0);
    swap.add_css_class("c-spin");
    // Krótkie streszczenie obok przycisku, żeby było widać, co jest włączone.
    let summarise: Rc<dyn Fn()> = {
        let (form, chosen) = (form.clone(), chosen.clone());
        Rc::new(move || {
            let f = form.borrow();
            let mut parts = Vec::new();
            if f.encrypt {
                parts.push("szyfrowanie".to_string());
            }
            if f.swap_gb != 4 {
                parts.push(format!("wymiana {} GB", f.swap_gb));
            }
            chosen.set_label(&if parts.is_empty() { "Nic nie wybrano".to_string() } else { format!("Wybrane: {}", parts.join(", ")) });
        })
    };
    let (p2, u, s) = (pass_field.clone(), ui.clone(), summarise.clone());
    encrypt.connect_toggled(move |c| {
        f.borrow_mut().encrypt = c.is_active();
        p2.set_visible(c.is_active());
        a();
        s();
        if c.is_active() {
            say(&u, Mood::Cover, "Zamknę wszystko na klucz.");
        }
    });
    let (f, a, s) = (form.clone(), apply.clone(), summarise.clone());
    swap.connect_value_changed(move |r| {
        f.borrow_mut().swap_gb = r.value() as u32;
        a();
        s();
    });
    let swap_row = row(10);
    swap_row.append(&label("Pamięć wymiany (GB)", "c-option-note"));
    swap_row.append(&swap);
    extras.append(&encrypt);
    extras.append(&pass_field);
    extras.append(&swap_row);
    extras.set_margin_start(34);
    revealer.set_child(Some(&extras));

    // Dwa kroki na jednej stronie; „Dalej” i „Wstecz” przełączają między nimi.
    let where_ = column(10);
    where_.append(&simple);
    where_.append(&manual);
    ui.disk_steps.add_named(&how, Some("how"));
    ui.disk_steps.add_named(&where_, Some("where"));
    ui.disk_steps.set_vhomogeneous(false);
    body.append(&ui.disk_steps);

    let reload: Rc<dyn Fn()> = {
        let (disks_box, parts_drop, sizes, form, apply, ui) = (disks_box.clone(), parts_drop.clone(), sizes.clone(), form.clone(), apply.clone(), ui.clone());
        let after = after.clone();
        Rc::new(move || {
            let mut disks = system::block_devices("disk");
            // Na sucho zwykle wszystkie dyski są w użyciu, a ekran warto obejrzeć.
            if disks.is_empty() && !ui.live {
                disks = system::example_disks();
            }
            let parts = system::block_devices("part");
            *sizes.borrow_mut() = disks.iter().chain(&parts).map(|d| (d.path.clone(), d.size_mb)).collect();
            after.set_visible(!disks.is_empty());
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
                let title = if d.model.is_empty() { d.path.clone() } else { d.model.clone() };
                let note = format!("{}  •  {}  •  {}\n{}", human(d.size_mb), d.medium, d.path, d.contents);
                let tile = choice_with(&drive_art(&ui, d.medium), &title, &note, i == 0, first.as_ref(), move |on| {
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

/// Porady pokazywane w trakcie instalacji.
const TIPS: [(&str, &str); 5] = [
    ("Aktualizacje bez strachu", "System aktualizuje się w całości. Jeśli coś pójdzie źle, przy starcie wybierzesz poprzednią wersję."),
    ("Sklep LStore", "Kolejne aplikacje doinstalujesz jednym kliknięciem, bez szukania po stronach."),
    ("Programy z innych systemów", "Amethyst przyjmuje pliki .deb, .rpm, AppImage i .exe w jednym miejscu."),
    ("Szukaj wszystkiego", "Jeden pasek znajduje aplikacje, okna i muzykę, a przy okazji liczy."),
    ("Nie chcesz tylko czekać?", "Kliknij „Zagraj” albo pięć razy Aksela. Instalacja idzie dalej."),
];

fn show_tip(ui: &Ui, n: usize) {
    let (title, body) = TIPS[n % TIPS.len()];
    ui.tip_title.set_label(title);
    ui.tip_body.set_label(body);
}

/// Postęp w obu paskach, szacowany czas i etap na liście motywów retro.
fn progress(ui: &Ui, step: &str, fraction: f64, started: std::time::Instant) {
    for (label, bar) in [(&ui.step_label, &ui.bar), (&ui.side_step, &ui.side_bar)] {
        label.set_label(step);
        bar.set_fraction(fraction);
    }
    let elapsed = started.elapsed().as_secs_f64();
    // Na samym początku nie ma z czego liczyć, więc nie zgadujemy.
    ui.eta.set_label(&if fraction >= 1.0 {
        "gotowe".to_string()
    } else if fraction < 0.05 || elapsed < 20.0 {
        "jeszcze liczę…".to_string()
    } else {
        format!("około {} min", (elapsed * (1.0 - fraction) / fraction / 60.0).ceil())
    });
    ui.position.set(8.0 + fraction.min(0.999));
    crate::ui::mark_phases(ui);
}

pub fn install(ui: &Rc<Ui>) {
    let holder = ui.stack.child_by_name("8").and_downcast::<gtk::Box>().expect("strona instalacji");
    while let Some(child) = holder.first_child() {
        holder.remove(&child);
    }
    holder.add_css_class("c-page");
    holder.set_spacing(12);
    let log = gtk::TextView::builder().editable(false).monospace(true).wrap_mode(gtk::WrapMode::WordChar).css_classes(["c-log"]).build();
    let scroll = gtk::ScrolledWindow::builder().child(&log).min_content_height(130).vexpand(true).build();
    let details = gtk::Expander::builder().label("Szczegóły").child(&scroll).build();
    let buttons = row(12);
    let tips = column(6);
    tips.add_css_class("c-tips");
    for w in [&ui.tip_title, &ui.tip_body] {
        w.unparent_from_box();
        tips.append(w);
    }
    for w in [ui.step_label.upcast_ref::<gtk::Widget>(), ui.bar.upcast_ref(), ui.games.upcast_ref()] {
        w.unparent_from_box();
    }
    holder.append(&tips);
    holder.append(&ui.step_label);
    holder.append(&ui.bar);
    holder.append(&buttons);
    buttons.append(&ui.games);
    holder.append(&details);
    let started = std::time::Instant::now();
    progress(ui, "Rozpoczynanie…", 0.0, started);
    show_tip(ui, 0);
    let running = Rc::new(Cell::new(true));
    let (u, going, mut n) = (ui.clone(), running.clone(), 0);
    gtk::glib::timeout_add_local(std::time::Duration::from_secs(9), move || {
        if !going.get() {
            return gtk::glib::ControlFlow::Break;
        }
        n += 1;
        show_tip(&u, n);
        gtk::glib::ControlFlow::Continue
    });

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
                            progress(&ui, v["title"].as_str().unwrap_or(""), fraction, started);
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
                    running.set(false);
                    if ok {
                        say(&ui, Mood::Happy, "Gotowe! Udało się.");
                        progress(&ui, if ui.live { "Gotowe! Wyjmij pendrive i uruchom ponownie." } else { "Tryb na sucho zakończony: nic nie zostało zmienione." }, 1.0, started);
                        ui.position.set(9.5);
                        crate::ui::mark_phases(&ui);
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
                        progress(&ui, &format!("Instalacja przerwana: {message}"), 0.0, started);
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

impl<W: IsA<gtk::Widget>> Unparent for W {
    fn unparent_from_box(&self) {
        if let Some(parent) = self.parent().and_downcast::<gtk::Box>() {
            parent.remove(self.upcast_ref::<gtk::Widget>());
        }
    }
}
