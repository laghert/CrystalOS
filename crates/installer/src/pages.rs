use crate::aksel::Aksel;
use crate::system;
use crate::zywy::{Mood, Zywy};
use adw::prelude::*;
use crystalos_core::catalog::Catalog;
use crystalos_core::config::{Disk, HomePartition, InstallConfig, User};
use crystalos_core::size::{estimate, human};
use crystalos_ui::{Cancel, Event, TaskView, spawn};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

macro_rules! ikona {
    ($name:literal) => {
        icon(include_bytes!(concat!("../assets/ikony/", $name, ".png")))
    };
}

const LOCALES: [(&str, &str); 4] = [("Polski", "pl_PL.UTF-8"), ("English", "en_US.UTF-8"), ("Deutsch", "de_DE.UTF-8"), ("Українська", "uk_UA.UTF-8")];
const LAYOUTS: [(&str, &str); 4] = [("Polski (programisty)", "pl"), ("US", "us"), ("Niemiecki", "de"), ("Ukraiński", "ua")];
const HOME_FS: [&str; 3] = ["btrfs", "ext4", "xfs"];

/// Odświeżanie listy sieci, dostępne też dla okienka z hasłem.
type SharedReload = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

struct Ui {
    live: bool,
    catalog: Catalog,
    cfg: RefCell<InstallConfig>,
    size: gtk::Label,
    error: gtk::Label,
    stack: gtk::Stack,
    title: gtk::Label,
    subtitle: gtk::Label,
    step: gtk::Label,
    steps: Vec<gtk::Box>,
    aksel: Aksel,
    zywy: Zywy,
    mascot: gtk::Stack,
    bubble: gtk::Label,
    back: gtk::Button,
    next: gtk::Button,
    page: Cell<usize>,
    password2: gtk::Entry,
    advanced: Cell<bool>,
    confirm: gtk::CheckButton,
    summary: gtk::Box,
    disk_size_mb: Cell<u64>,
}

const PAGES: [(&str, &str, &str); 9] = [
    ("W jakim języku rozmawiamy?", "Kliknij powitanie. Klawiaturę i strefę ustawisz niżej.", "Język i region"),
    ("Sieć", "Instalator pobierze system z internetu.", "Sieć"),
    ("Twoje konto", "Tym hasłem odblokujesz komputer.", "Konto"),
    ("Pulpit", "Wygląd i sposób obsługi komputera.", "Pulpit"),
    ("Sterowniki i zgodność", "Kodeki i sterowniki Wi-Fi są już w systemie.", "Sterowniki i zgodność"),
    ("Dysk", "Gdzie zainstalować system.", "Dysk"),
    ("Aplikacje", "Pliki, wideo, terminal i sklep z aplikacjami są już w systemie.", "Aplikacje"),
    ("Podsumowanie", "Ostatnia chwila na zmiany. Po „Zainstaluj” dysk zostanie skasowany.", "Podsumowanie"),
    ("Instalacja", "Możesz zostawić komputer. Nie wyłączaj go.", "Instalacja"),
];

fn refresh_size(ui: &Ui) {
    let s = estimate(&ui.catalog, &ui.cfg.borrow());
    ui.size.set_label(&format!("Pobranie ~{}  •  Na dysku ~{}", human(s.download), human(s.disk)));
}

fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let clamp = adw::Clamp::builder()
        .maximum_size(720)
        .child(child)
        .margin_top(8)
        .margin_bottom(24)
        .margin_start(24)
        .margin_end(24)
        .build();
    gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build()
}

fn column() -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, 24)
}

fn group(title: &str, description: &str) -> adw::PreferencesGroup {
    adw::PreferencesGroup::builder().title(title).description(description).build()
}

fn switch(g: &adw::PreferencesGroup, title: &str, subtitle: &str, value: bool, set: impl Fn(bool) + 'static) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder().title(title).subtitle(subtitle).active(value).build();
    row.connect_active_notify(move |r| set(r.is_active()));
    g.add(&row);
    row
}

fn combo(g: &adw::PreferencesGroup, title: &str, items: &[&str], selected: u32, set: impl Fn(usize) + 'static) -> adw::ComboRow {
    let row = adw::ComboRow::builder().title(title).model(&gtk::StringList::new(items)).build();
    row.set_selected(selected);
    row.connect_selected_notify(move |r| set(r.selected() as usize));
    g.add(&row);
    row
}

/// Wiersz z polem wyboru; `radio` łączy je w grupę jednokrotnego wyboru.
fn check(g: &adw::PreferencesGroup, title: &str, subtitle: &str, value: bool, radio: Option<&gtk::CheckButton>, set: impl Fn(bool) + 'static) -> gtk::CheckButton {
    let button = gtk::CheckButton::builder().active(value).valign(gtk::Align::Center).group_opt(radio).build();
    let row = adw::ActionRow::builder().title(title).subtitle(subtitle).activatable_widget(&button).build();
    row.add_prefix(&button);
    button.connect_toggled(move |b| set(b.is_active()));
    g.add(&row);
    button
}

trait GroupOpt {
    fn group_opt(self, group: Option<&gtk::CheckButton>) -> Self;
}

impl GroupOpt for gtk::builders::CheckButtonBuilder {
    fn group_opt(self, group: Option<&gtk::CheckButton>) -> Self {
        match group {
            Some(g) => self.group(g),
            None => self,
        }
    }
}

fn mb(download: u64, disk: u64) -> String {
    if download == 0 && disk == 0 {
        return "nic do pobrania".into();
    }
    format!("+{} do pobrania, +{} na dysku", human(download), human(disk))
}

pub fn build(app: &adw::Application, live: bool) {
    let catalog = Catalog::builtin();
    // Zrzuty ekranu i przeglądanie stron bez klikania; tylko „na sucho”.
    let demo: Option<usize> = (!live).then(|| std::env::var("CRYSTALOS_PAGE").ok()?.parse().ok()).flatten();
    let nvidia = system::has_nvidia();
    let mut cfg = InstallConfig {
        locale: LOCALES[0].1.into(),
        keyboard: LAYOUTS[0].1.into(),
        timezone: system::timezone(),
        hostname: "crystal".into(),
        user: User { name: String::new(), full_name: String::new(), password: String::new(), admin: true, autologin: false },
        desktop: catalog.desktop[0].id.clone(),
        nvidia,
        compat: vec!["appimage".into()],
        apps: catalog.app.iter().filter(|a| a.id == "firefox").map(|a| a.id.clone()).collect(),
        disk: Disk::Auto { device: String::new(), passphrase: None, swap_gb: 4 },
    };
    if demo.is_some() {
        cfg.user = User { name: "ola".into(), full_name: "Ola".into(), password: "przykladowe".into(), admin: true, autologin: false };
        cfg.disk = Disk::Auto { device: "/dev/vda".into(), passphrase: None, swap_gb: 4 };
        cfg.apps.push("spotify".into());
    }
    let ui = Rc::new(Ui {
        live,
        catalog,
        cfg: RefCell::new(cfg),
        size: gtk::Label::builder().css_classes(["dim-label"]).build(),
        error: gtk::Label::builder().css_classes(["error"]).wrap(true).build(),
        stack: gtk::Stack::builder().vexpand(true).build(),
        title: gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["crystal-title"]).build(),
        subtitle: gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["dim-label"]).build(),
        step: gtk::Label::builder().xalign(0.0).css_classes(["caption", "dim-label"]).build(),
        steps: PAGES.iter().map(|p| dot(p.2)).collect(),
        aksel: Aksel::new(),
        zywy: Zywy::new(),
        mascot: gtk::Stack::new(),
        bubble: gtk::Label::builder().wrap(true).max_width_chars(26).justify(gtk::Justification::Center).halign(gtk::Align::Center).css_classes(["crystal-bubble"]).build(),
        back: gtk::Button::with_label("Wstecz"),
        next: gtk::Button::builder().label("Dalej").css_classes(["suggested-action"]).build(),
        page: Cell::new(0),
        password2: password_entry("Wpisz jeszcze raz", &ikona!("klodka-ok")),
        advanced: Cell::new(false),
        confirm: gtk::CheckButton::builder().label("Rozumiem, że dane na wybranych partycjach zostaną skasowane").css_classes(["crystal-danger"]).build(),
        summary: column(),
        disk_size_mb: Cell::new(0),
    });

    let pages: [gtk::Widget; 9] = [
        page_region(&ui).upcast(),
        page_network(&ui).upcast(),
        page_account(&ui).upcast(),
        page_desktop(&ui).upcast(),
        page_extras(&ui, nvidia).upcast(),
        page_disk(&ui).upcast(),
        page_apps(&ui).upcast(),
        page_summary(&ui).upcast(),
        gtk::Box::new(gtk::Orientation::Vertical, 0).upcast(),
    ];
    for (i, p) in pages.iter().enumerate() {
        ui.stack.add_named(p, Some(&i.to_string()));
    }

    let header = gtk::Box::builder().spacing(14).css_classes(["crystal-header"]).build();
    let logo = gtk::Picture::for_paintable(&gtk::gdk::Texture::from_bytes(&gtk::glib::Bytes::from_static(include_bytes!("../assets/logo.png"))).expect("wbudowany PNG"));
    logo.set_can_shrink(true);
    logo.set_size_request(153, 36);
    logo.set_halign(gtk::Align::Start);
    logo.set_alternative_text(Some("CrystalOS"));
    let badge = gtk::Box::builder().css_classes(["crystal-badge"]).valign(gtk::Align::Center).build();
    badge.append(&logo);
    header.append(&badge);
    let dots = gtk::Box::builder().spacing(7).hexpand(true).halign(gtk::Align::Center).valign(gtk::Align::Center).build();
    for d in &ui.steps {
        dots.append(d);
    }
    header.append(&dots);
    if !live {
        header.append(&gtk::Label::builder().label("TRYB NA SUCHO").css_classes(["crystal-badge", "heading"]).valign(gtk::Align::Center).build());
    }

    let side = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).valign(gtk::Align::End).margin_start(20).width_request(380).margin_bottom(20).build();
    ui.aksel.set_size_request(380, 380);
    ui.zywy.set_size_request(380, 420);
    ui.mascot.add_named(&ui.aksel, Some("klatki"));
    ui.mascot.add_named(&ui.zywy, Some("zywy"));
    ui.mascot.set_transition_type(gtk::StackTransitionType::Crossfade);
    side.append(&ui.bubble);
    side.append(&ui.mascot);
    let click = gtk::GestureClick::new();
    let u = ui.clone();
    click.connect_released(move |_, _, _, _| say(&u, "party", "Hihi! To łaskocze!"));
    ui.aksel.add_controller(click);

    let head = gtk::Box::new(gtk::Orientation::Vertical, 4);
    for l in [&ui.title, &ui.subtitle] {
        head.append(l);
    }
    let head = adw::Clamp::builder().maximum_size(720).child(&head).margin_top(12).margin_bottom(14).margin_start(24).margin_end(24).build();
    let nav = gtk::Box::builder().spacing(12).css_classes(["crystal-nav"]).build();
    nav.append(&ui.back);
    nav.append(&gtk::Box::builder().hexpand(true).build());
    ui.size.add_css_class("crystal-size");
    ui.size.set_valign(gtk::Align::Center);
    nav.append(&ui.size);
    nav.append(&ui.next);
    let main = gtk::Box::new(gtk::Orientation::Vertical, 0);
    main.set_hexpand(true);
    main.append(&head);
    main.append(&ui.stack);
    // Komunikat nad przyciskami ma całą szerokość także na małym ekranie.
    ui.error.set_margin_start(24);
    ui.error.set_margin_end(24);
    main.append(&ui.error);
    main.append(&nav);
    let middle = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    middle.set_vexpand(true);
    middle.append(&side);
    middle.append(&main);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&header);
    root.append(&middle);
    let stage = gtk::Overlay::new();
    stage.set_child(Some(&crate::scena::Scena::new()));
    stage.add_overlay(&crate::skala::Skala::new(&root));
    let win = adw::ApplicationWindow::builder().application(app).title("Instalator CrystalOS").content(&stage).default_width(1024).default_height(720).width_request(360).height_request(300).css_classes(["crystal-installer"]).build();
    // Mały ekran albo duże skalowanie: Aksel ustępuje miejsca formularzom.
    let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(adw::BreakpointConditionLengthType::MaxWidth, 900.0, adw::LengthUnit::Px));
    narrow.add_setter(&side, "visible", Some(&false.to_value()));
    win.add_breakpoint(narrow);
    let keys = gtk::ShortcutController::new();
    keys.set_scope(gtk::ShortcutScope::Global);
    for (trigger, forward) in [("<Alt>Right", true), ("<Alt>Left", false)] {
        let u = ui.clone();
        keys.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string(trigger),
            Some(gtk::CallbackAction::new(move |_, _| {
                let button = if forward { &u.next } else { &u.back };
                if button.is_visible() {
                    button.emit_clicked();
                }
                gtk::glib::Propagation::Stop
            })),
        ));
    }
    win.add_controller(keys);
    win.set_default_widget(Some(&ui.next));

    let u = ui.clone();
    ui.back.connect_clicked(move |_| show(&u, u.page.get().saturating_sub(1)));
    let u = ui.clone();
    ui.next.connect_clicked(move |_| advance(&u));

    refresh_size(&ui);
    let start = demo.unwrap_or(0).min(PAGES.len() - 1);
    show(&ui, start);
    win.fullscreen();
    win.present();
    if start == 8 {
        install(&ui);
    }
}

fn show(ui: &Rc<Ui>, page: usize) {
    ui.page.set(page);
    set_error(ui, "");
    ui.stack.set_visible_child_name(&page.to_string());
    let (title, subtitle, _) = PAGES[page];
    ui.title.set_label(title);
    ui.subtitle.set_label(subtitle);
    ui.step.set_label(&format!("Krok {} z {}", page + 1, PAGES.len()));
    for (i, dot) in ui.steps.iter().enumerate() {
        dot.set_css_classes(match i.cmp(&page) {
            std::cmp::Ordering::Less => &["crystal-dot", "done"],
            std::cmp::Ordering::Equal => &["crystal-dot", "current"],
            std::cmp::Ordering::Greater => &["crystal-dot"],
        });
    }
    ui.mascot.set_visible_child_name(if page == 2 { "zywy" } else { "klatki" });
    let (anim, text) = MOODS[page];
    say(ui, anim, text);
    if let Some(child) = ui.stack.visible_child() {
        calcite::motion::fade_in(&child);
    }
    ui.back.set_visible(page > 0 && page < 8);
    ui.next.set_visible(page < 8);
    ui.next.set_label(if page == 7 { "Zainstaluj" } else { "Dalej" });
    if page == 7 {
        ui.confirm.set_active(false);
        fill_summary(ui);
        ui.confirm.grab_focus();
    } else if let Some(child) = ui.stack.visible_child() {
        // Klawiatura od razu trafia w pierwsze pole nowej strony.
        // Bez czyszczenia GTK potrafi zacząć od poprzedniego fokusu i przeskoczyć pierwsze pole.
        if let Some(root) = child.root() {
            root.set_focus(None::<&gtk::Widget>);
        }
        child.child_focus(gtk::DirectionType::TabForward);
    }
}

fn set_error(ui: &Ui, text: &str) {
    ui.error.set_label(text);
    ui.error.set_visible(!text.is_empty());
}

fn dot(name: &str) -> gtk::Box {
    gtk::Box::builder().css_classes(["crystal-dot"]).valign(gtk::Align::Center).tooltip_text(name).build()
}

/// Co Aksel robi i mówi na kolejnych stronach.
const MOODS: [(&str, &str); 9] = [
    ("wave", "Cześć! Jestem Aksel.\nPomogę Ci się rozgościć."),
    ("listen", "Nasłuchuję sieci…"),
    ("badge", "Jak masz na imię?"),
    ("think", "Który pulpit wybierasz?"),
    ("think", "Sprawdzę, czy coś trzeba dołożyć."),
    ("measure", "Zmierzę Twój dysk."),
    ("party", "Co jeszcze zainstalować?"),
    ("serious", "Przeczytaj uważnie, zanim zainstalujesz."),
    ("fetch", "Pobieram pliki z serwera."),
];

/// Animacje „na chwilę” wracają do spokojnej pozy.
fn say(ui: &Ui, anim: &str, text: &str) {
    ui.aksel.play(anim, matches!(anim, "wave" | "party").then_some("idle"));
    ui.zywy.set_mood(match anim {
        "cover" => Mood::Cover,
        "peek" => Mood::Peek,
        "weak" => Mood::Weak,
        "strong" => Mood::Strong,
        "party" => Mood::Happy,
        _ => Mood::Card,
    });
    ui.bubble.set_label(text);
}

fn check_page(ui: &Ui, page: usize) -> Result<(), String> {
    use crystalos_core::config as c;
    let cfg = ui.cfg.borrow();
    match page {
        1 if ui.live && !system::online() => Err("Brak internetu. Połącz się z siecią, aby pobrać system.".into()),
        2 => {
            c::validate_username(&cfg.user.name)?;
            c::validate_password(&cfg.user.password)?;
            if ui.password2.text() != cfg.user.password.as_str() {
                return Err("Hasła nie są takie same.".into());
            }
            c::validate_hostname(&cfg.hostname)
        }
        5 => {
            cfg.validate(&ui.catalog).map_err(|e| {
                if e.starts_with("Niepoprawne urządzenie") { "Wybierz dysk lub wszystkie wymagane partycje.".into() } else { e }
            })?;
            let need = estimate(&ui.catalog, &cfg).required_disk_mb(cfg.disk.swap_gb());
            let have = ui.disk_size_mb.get();
            if have < need {
                return Err(format!("Za mało miejsca: potrzeba około {}, wybrane ma {}.", human(need), human(have)));
            }
            Ok(())
        }
        7 if !ui.confirm.is_active() => Err("Zaznacz potwierdzenie pod podsumowaniem.".into()),
        7 => cfg.validate(&ui.catalog),
        _ => Ok(()),
    }
}

fn advance(ui: &Rc<Ui>) {
    let page = ui.page.get();
    if let Err(e) = check_page(ui, page) {
        set_error(ui, &e);
        return;
    }
    show(ui, page + 1);
    if page == 7 {
        install(ui);
    }
}

/// Powitanie w każdym z języków i to, co Aksel mówi po wyborze.
const GREETINGS: [(&str, &str); 4] = [("Cześć!", "Super, mówimy po polsku."), ("Hello!", "Great, English it is!"), ("Hallo!", "Prima, auf Deutsch!"), ("Привіт!", "Чудово, українською!")];

fn pill(items: &[&str], selected: u32, label: &str, set: impl Fn(usize) + 'static) -> gtk::DropDown {
    let drop = gtk::DropDown::from_strings(items);
    drop.set_selected(selected);
    drop.add_css_class("crystal-pill");
    drop.set_tooltip_text(Some(label));
    drop.update_property(&[gtk::accessible::Property::Label(label)]);
    drop.connect_selected_notify(move |d| set(d.selected() as usize));
    drop
}

fn page_region(ui: &Rc<Ui>) -> gtk::ScrolledWindow {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 26);
    body.set_margin_start(8);
    body.set_margin_end(24);
    let grid = gtk::Grid::builder().row_spacing(18).column_spacing(18).column_homogeneous(true).build();
    let mut first: Option<gtk::ToggleButton> = None;
    for (i, ((name, locale), (hello, reply))) in LOCALES.into_iter().zip(GREETINGS).enumerate() {
        let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text.append(&gtk::Label::builder().label(hello).css_classes(["hello"]).build());
        text.append(&gtk::Label::builder().label(name).css_classes(["name"]).build());
        let tile = gtk::ToggleButton::builder().child(&text).css_classes(["crystal-lang", &format!("l{i}")]).build();
        tile.set_group(first.as_ref());
        if first.is_none() {
            tile.set_active(true);
            first = Some(tile.clone());
        }
        let u = ui.clone();
        tile.connect_toggled(move |t| {
            if t.is_active() {
                u.cfg.borrow_mut().locale = locale.into();
                say(&u, "party", reply);
            }
        });
        grid.attach(&tile, (i % 2) as i32, (i / 2) as i32, 1, 1);
    }
    body.append(&grid);

    let pills = gtk::Box::builder().spacing(14).homogeneous(true).build();
    let u = ui.clone();
    pills.append(&pill(&LAYOUTS.map(|l| l.0), 0, "Układ klawiatury", move |i| u.cfg.borrow_mut().keyboard = LAYOUTS[i].1.into()));
    let tz = ui.cfg.borrow().timezone.clone();
    let zones = system::timezones();
    let names: Vec<&str> = zones.iter().map(String::as_str).collect();
    let selected = zones.iter().position(|z| *z == tz).unwrap_or(0);
    ui.cfg.borrow_mut().timezone = zones[selected].clone();
    let (u, list) = (ui.clone(), zones.clone());
    let zone = pill(&names, selected as u32, "Strefa czasowa", move |i| {
        if let Some(z) = list.get(i) {
            u.cfg.borrow_mut().timezone = z.clone();
        }
    });
    zone.set_expression(Some(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string")));
    zone.set_enable_search(true);
    zone.set_search_match_mode(gtk::StringFilterMatchMode::Substring);
    pills.append(&zone);
    body.append(&pills);
    scrolled(&body)
}

fn page_network(ui: &Rc<Ui>) -> gtk::ScrolledWindow {
    let body = column();
    let status = adw::ActionRow::builder().title("Stan połączenia").build();
    let top = group("", "Kabel Ethernet łączy się sam. Wi-Fi wybierz z listy.");
    top.add(&status);
    let refresh = gtk::Button::with_label("Odśwież listę");
    refresh.set_halign(gtk::Align::Start);
    let list = gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
    body.append(&top);
    let empty = gtk::Label::builder().label("Nie widać żadnych sieci Wi-Fi.").css_classes(["dim-label"]).build();
    body.append(&list);
    body.append(&empty);
    body.append(&refresh);

    let reload: Rc<dyn Fn()> = {
        let (status, list, live) = (status.clone(), list.clone(), ui.live);
        let weak_self: SharedReload = Rc::default();
        let again = weak_self.clone();
        let f: Rc<dyn Fn()> = Rc::new(move || {
            status.set_subtitle(if system::online() { "Połączono z internetem" } else { "Brak połączenia" });
            list.remove_all();
            let found = system::wifi_list();
            list.set_visible(!found.is_empty());
            empty.set_visible(found.is_empty());
            for w in found {
                let row = adw::ActionRow::builder()
                    .title(gtk::glib::markup_escape_text(&w.ssid))
                    .subtitle(format!("Sygnał {}%{}{}", w.signal, if w.secured { ", zabezpieczona" } else { "" }, if w.active { ", połączona" } else { "" }))
                    .activatable(true)
                    .build();
                let again = again.clone();
                let status = status.clone();
                row.connect_activated(move |row| {
                    if !live {
                        status.set_subtitle("Tryb na sucho: nie zmieniam połączeń");
                        return;
                    }
                    connect_dialog(row, &w.ssid, w.secured, &status, again.borrow().clone());
                });
                list.append(&row);
            }
        });
        *weak_self.borrow_mut() = Some(f.clone());
        f
    };
    let r = reload.clone();
    refresh.connect_clicked(move |_| r());
    body.connect_map(move |_| reload());
    scrolled(&body)
}

fn connect_dialog(parent: &adw::ActionRow, ssid: &str, secured: bool, status: &adw::ActionRow, reload: Option<Rc<dyn Fn()>>) {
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
        status.set_subtitle("Łączenie…");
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
                        status.set_subtitle("Nie udało się połączyć. Sprawdź hasło.");
                    }
                }
            }
        });
    });
    dialog.present(Some(parent));
}

/// Własne ikony w stylu instalatora (assets/ikony), wbudowane w program.
fn icon(png: &'static [u8]) -> gtk::gdk::Texture {
    gtk::gdk::Texture::from_bytes(&gtk::glib::Bytes::from_static(png)).expect("wbudowany PNG")
}

fn text_entry(text: &str, placeholder: &str, left: &gtk::gdk::Texture) -> gtk::Entry {
    let entry = gtk::Entry::builder().text(text).placeholder_text(placeholder).hexpand(true).activates_default(true).css_classes(["crystal-field"]).build();
    entry.set_icon_from_paintable(gtk::EntryIconPosition::Primary, Some(left));
    entry
}

fn password_entry(placeholder: &str, left: &gtk::gdk::Texture) -> gtk::Entry {
    let entry = text_entry("", placeholder, left);
    entry.set_visibility(false);
    entry.set_input_purpose(gtk::InputPurpose::Password);
    entry.set_icon_from_paintable(gtk::EntryIconPosition::Secondary, Some(&ikona!("oko")));
    entry.set_icon_tooltip_text(gtk::EntryIconPosition::Secondary, Some("Pokaż albo ukryj hasło"));
    entry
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

/// Pole w jednej karcie: kolorowy nagłówek zrośnięty z miejscem do pisania.
fn field(title: &str, control: &impl IsA<gtk::Widget>) -> gtk::Box {
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["crystal-card"]).overflow(gtk::Overflow::Hidden).build();
    let label = gtk::Label::builder().label(title).xalign(0.0).css_classes(["crystal-card-head"]).build();
    label.set_mnemonic_widget(Some(control));
    card.append(&label);
    card.append(control);
    card
}

/// Duży kafel włącz/wyłącz z ikoną i opisem.
fn option_card(picture: &gtk::gdk::Texture, title: &str, note: &str, on: bool, set: impl Fn(bool) + 'static) -> gtk::ToggleButton {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    let symbol = gtk::Image::from_paintable(Some(picture));
    symbol.set_pixel_size(40);
    let texts = gtk::Box::new(gtk::Orientation::Vertical, 1);
    texts.set_hexpand(true);
    texts.append(&gtk::Label::builder().label(title).xalign(0.0).css_classes(["crystal-option-title"]).build());
    texts.append(&gtk::Label::builder().label(note).xalign(0.0).wrap(true).max_width_chars(20).css_classes(["crystal-option-note"]).build());
    let state = gtk::Label::builder().label(if on { "TAK" } else { "NIE" }).css_classes(["crystal-option-state"]).valign(gtk::Align::Center).build();
    row.append(&symbol);
    row.append(&texts);
    row.append(&state);
    let button = gtk::ToggleButton::builder().child(&row).active(on).hexpand(true).css_classes(["crystal-option"]).build();
    button.connect_toggled(move |b| {
        state.set_label(if b.is_active() { "TAK" } else { "NIE" });
        set(b.is_active());
    });
    button
}

fn page_account(ui: &Rc<Ui>) -> gtk::ScrolledWindow {
    let user = ui.cfg.borrow().user.clone();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 11);
    body.set_margin_end(24);
    body.set_margin_start(8);

    let full = text_entry(&user.full_name, "np. Ola Nowak", &ikona!("osoba"));
    full.add_css_class("big");
    let login = text_entry(&user.name, "ola", &ikona!("osoba"));
    let host = text_entry("crystal", "crystal", &ikona!("komputer"));
    body.append(&field("Jak masz na imię?", &full));
    let ids = gtk::Box::builder().spacing(14).homogeneous(true).build();
    ids.append(&field("Nazwa do logowania", &login));
    ids.append(&field("Nazwa komputera", &host));
    body.append(&ids);

    let password = password_entry("Wymyśl hasło", &ikona!("klodka"));
    password.set_text(&user.password);
    let again = ui.password2.clone();
    again.set_text(&user.password);
    let pair = gtk::Box::builder().spacing(14).homogeneous(true).build();
    pair.append(&field("Hasło", &password));
    pair.append(&field("Powtórz hasło", &again));
    body.append(&pair);

    // Pięć kryształów siły i jedno zdanie, co z hasłem.
    let meter = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    let gems: Vec<gtk::Box> = (0..5).map(|_| gtk::Box::builder().css_classes(["crystal-gem"]).hexpand(true).build()).collect();
    for gem in &gems {
        meter.append(gem);
    }
    let verdict = gtk::Label::builder().width_chars(24).xalign(1.0).css_classes(["crystal-verdict"]).build();
    meter.append(&verdict);
    body.append(&meter);

    let options = gtk::Box::builder().spacing(14).homogeneous(true).build();
    let u = ui.clone();
    options.append(&option_card(&ikona!("korona"), "Administrator", "Może zmieniać system", user.admin, move |v| u.cfg.borrow_mut().user.admin = v));
    let u = ui.clone();
    options.append(&option_card(&ikona!("piorun"), "Bez logowania", "Start prosto na pulpit", user.autologin, move |v| u.cfg.borrow_mut().user.autologin = v));
    body.append(&options);

    let u = ui.clone();
    let (p, a) = (password.clone(), again.clone());
    let review: Rc<dyn Fn()> = Rc::new(move || {
        let (first, second) = (p.text(), a.text());
        let score = strength(&first);
        for (i, gem) in gems.iter().enumerate() {
            gem.set_css_classes(if i < score { &["crystal-gem", "on"] } else { &["crystal-gem"] });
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
        verdict.set_css_classes(&["crystal-verdict", class]);
        u.cfg.borrow_mut().user.password = first.into();
    });
    review();

    let u = ui.clone();
    let card = move |u: &Ui| {
        let cfg = u.cfg.borrow();
        u.zywy.set_card(&cfg.user.full_name, &cfg.user.name);
    };
    card(&u);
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
        let cfg = u.cfg.borrow();
        u.zywy.set_card(&cfg.user.full_name, &cfg.user.name);
    });
    let u = ui.clone();
    host.connect_changed(move |f| u.cfg.borrow_mut().hostname = f.text().into());

    for entry in [&password, &again] {
        // Oko w polu pokazuje hasło, a Aksel wtedy podgląda jednym okiem.
        let u = ui.clone();
        entry.connect_icon_press(move |e, _| {
            let show = !gtk::prelude::EntryExt::is_visible(e);
            e.set_visibility(show);
            let eye = if show { ikona!("oko-zamkniete") } else { ikona!("oko") };
            e.set_icon_from_paintable(gtk::EntryIconPosition::Secondary, Some(&eye));
            if show {
                say(&u, "peek", "No dobra, zerknę jednym okiem…");
            } else {
                say(&u, "cover", "Nie patrzę!");
            }
        });
        let review = review.clone();
        entry.connect_changed(move |_| review());
        let focus = gtk::EventControllerFocus::new();
        let (u, e) = (ui.clone(), entry.clone());
        focus.connect_enter(move |_| {
            if gtk::prelude::EntryExt::is_visible(&e) {
                say(&u, "peek", "No dobra, zerknę jednym okiem…");
            } else {
                say(&u, "cover", "Nie patrzę!");
            }
        });
        let (u, p) = (ui.clone(), password.clone());
        focus.connect_leave(move |_| match strength(&p.text()) {
            0 => say(&u, "badge", "Teraz hasło. Nie będę patrzył."),
            1..=2 => say(&u, "weak", "Trochę słabe. Dłuższe będzie lepsze."),
            3 => say(&u, "badge", "Może być. Cyfra albo znak pomoże."),
            _ => say(&u, "strong", "Mocne jak kryształ!"),
        });
        entry.add_controller(focus);
    }
    // Tylko do zrzutów ekranu w trybie na sucho.
    if !ui.live && std::env::var_os("CRYSTALOS_FOCUS").is_some() {
        let p = password.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_secs(2), move || {
            p.grab_focus();
        });
    }
    scrolled(&body)
}

fn page_desktop(ui: &Rc<Ui>) -> gtk::ScrolledWindow {
    let grid = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true).max_children_per_line(2).valign(gtk::Align::Start).min_children_per_line(2).column_spacing(12).row_spacing(12).build();
    let mut first: Option<gtk::ToggleButton> = None;
    for d in &ui.catalog.desktop {
        let text = gtk::Box::new(gtk::Orientation::Vertical, 6);
        text.append(&gtk::Label::builder().label(&d.name).xalign(0.0).css_classes(["title-3"]).build());
        text.append(&gtk::Label::builder().label(&d.summary).xalign(0.0).yalign(0.0).wrap(true).height_request(44).build());
        text.append(&gtk::Label::builder().label(mb(d.download, d.disk)).xalign(0.0).wrap(true).css_classes(["dim-label", "caption"]).build());
        let card = gtk::ToggleButton::builder().child(&text).css_classes(["flat", "crystal-choice"]).build();
        match &first {
            Some(f) => card.set_group(Some(f)),
            None => {
                card.set_active(true);
                first = Some(card.clone());
            }
        }
        let (u, id) = (ui.clone(), d.id.clone());
        card.connect_toggled(move |b| {
            if b.is_active() {
                u.cfg.borrow_mut().desktop = id.clone();
                refresh_size(&u);
            }
        });
        let child = gtk::FlowBoxChild::builder().child(&card).focusable(false).build();
        grid.append(&child);
    }
    scrolled(&grid)
}

fn toggle(list: &mut Vec<String>, id: &str, on: bool) {
    list.retain(|x| x != id);
    if on {
        list.push(id.into());
    }
}

fn page_extras(ui: &Rc<Ui>, nvidia: bool) -> gtk::ScrolledWindow {
    let body = column();
    let d = group("Dodatkowe sterowniki", "");
    if let Some(drv) = ui.catalog.driver.get("nvidia") {
        let hint = if nvidia { "Wykryto kartę NVIDIA. " } else { "" };
        let u = ui.clone();
        check(&d, &drv.name, &format!("{hint}{}", mb(drv.download, drv.disk)), nvidia, None, move |on| {
            u.cfg.borrow_mut().nvidia = on;
            refresh_size(&u);
        });
    }
    body.append(&d);
    let g = group("Programy z innych systemów", "Pobierane po pierwszym uruchomieniu.");
    for c in &ui.catalog.compat {
        let mut sub = format!("{} ({})", c.summary, mb(c.download, c.disk));
        if let Some(w) = &c.warning {
            sub = format!("{sub}\n⚠ {w}");
        }
        let (u, id) = (ui.clone(), c.id.clone());
        check(&g, &c.name, &sub, ui.cfg.borrow().compat.contains(&c.id), None, move |on| {
            toggle(&mut u.cfg.borrow_mut().compat, &id, on);
            refresh_size(&u);
        });
    }
    body.append(&g);
    scrolled(&body)
}

fn page_apps(ui: &Rc<Ui>) -> gtk::ScrolledWindow {
    let body = column();
    let mut categories: Vec<&str> = Vec::new();
    for a in &ui.catalog.app {
        if !categories.contains(&a.category.as_str()) {
            categories.push(&a.category);
        }
    }
    for cat in categories {
        let g = group(cat, "");
        for a in ui.catalog.app.iter().filter(|a| a.category == cat) {
            let mut sub = mb(a.download, a.disk);
            if a.recommended {
                sub = format!("Polecane • {sub}");
            }
            if let Some(n) = &a.note {
                sub = format!("{sub}\n{n}");
            }
            let (u, id) = (ui.clone(), a.id.clone());
            check(&g, &a.name, &sub, ui.cfg.borrow().apps.contains(&a.id), None, move |on| {
                toggle(&mut u.cfg.borrow_mut().apps, &id, on);
                refresh_size(&u);
            });
        }
        body.append(&g);
    }
    scrolled(&body)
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

fn page_disk(ui: &Rc<Ui>) -> gtk::ScrolledWindow {
    let body = column();
    let form = Rc::new(RefCell::new(DiskForm { swap_gb: 4, ..DiskForm::default() }));
    let sizes: Rc<RefCell<Vec<(String, u64)>>> = Rc::default();
    let apply: Rc<dyn Fn()> = {
        let (ui, form, sizes) = (ui.clone(), form.clone(), sizes.clone());
        Rc::new(move || apply_disk(&ui, &form.borrow(), &sizes.borrow()))
    };
    macro_rules! set {
        ($field:ident) => {{
            let (form, apply) = (form.clone(), apply.clone());
            move |v| {
                form.borrow_mut().$field = v;
                apply();
            }
        }};
    }

    let mode = group("", "");
    let simple = group("Cały dysk", "Wszystkie dane na wybranym dysku zostaną skasowane.");
    let manual = group("Ręczny wybór partycji", "Utwórz partycje w narzędziu dysków, potem przypisz je tutaj. System wymaga Btrfs; partycja /boot zawsze jest formatowana (ext4).");
    manual.set_visible(false);

    // Pełna nazwa dysku pod tytułem: pomyłka kasuje dane, więc nie może być ucięta.
    let disk_row = adw::ComboRow::builder().title("Dysk").build();
    disk_row.set_use_subtitle(true);
    simple.add(&disk_row);
    let part_rows: Vec<adw::ComboRow> = ["EFI (FAT32)", "/boot (min. 1 GB)", "System (Btrfs)", "Katalog domowy (opcjonalnie)"]
        .iter()
        .map(|t| {
            let r = adw::ComboRow::builder().title(*t).build();
            manual.add(&r);
            r
        })
        .collect();
    switch(&manual, "Sformatuj EFI", "Wyłączone zachowuje inne systemy (dual boot)", false, set!(format_efi));
    let (f, a) = (form.clone(), apply.clone());
    combo(&manual, "System plików katalogu domowego", &HOME_FS, 0, move |i| {
        f.borrow_mut().home_fs = i;
        a();
    });
    switch(&manual, "Sformatuj katalog domowy", "Kasuje pliki użytkownika", false, set!(format_home));
    let tools = adw::ActionRow::builder().title("Narzędzie dysków").subtitle("Tworzenie i zmiana partycji").activatable(true).build();
    manual.add(&tools);

    let reload: Rc<dyn Fn()> = {
        let (disk_row, part_rows, sizes, form, apply) = (disk_row.clone(), part_rows.clone(), sizes.clone(), form.clone(), apply.clone());
        Rc::new(move || {
            let disks = system::block_devices("disk");
            let parts = system::block_devices("part");
            *sizes.borrow_mut() = disks.iter().chain(&parts).map(|d| (d.path.clone(), d.size_mb)).collect();
            let labels: Vec<&str> = disks.iter().map(|d| d.label.as_str()).collect();
            disk_row.set_model(Some(&gtk::StringList::new(&labels)));
            form.borrow_mut().device = disks.first().map(|d| d.path.clone()).unwrap_or_default();
            let mut labels = vec!["— nie wybrano —"];
            labels.extend(parts.iter().map(|d| d.label.as_str()));
            for r in &part_rows {
                r.set_model(Some(&gtk::StringList::new(&labels)));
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

    let (f, a, s) = (form.clone(), apply.clone(), sizes.clone());
    disk_row.connect_selected_notify(move |r| {
        let path = r.selected_item().and_downcast::<gtk::StringObject>().map(|o| o.string().split_whitespace().next().unwrap_or("").to_string());
        if let Some(p) = path.filter(|p| s.borrow().iter().any(|x| &x.0 == p)) {
            f.borrow_mut().device = p;
            a();
        }
    });
    for (i, row) in part_rows.iter().enumerate() {
        let (f, a) = (form.clone(), apply.clone());
        row.connect_selected_notify(move |r| {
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
    }
    let r = reload.clone();
    tools.connect_activated(move |_| {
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

    let (u, a, m, s) = (ui.clone(), apply.clone(), manual.clone(), simple.clone());
    switch(&mode, "Tryb zaawansowany", "Własne partycje i punkty montowania", false, move |v| {
        u.advanced.set(v);
        m.set_visible(v);
        s.set_visible(!v);
        a();
    });

    let extra = group("Szyfrowanie i pamięć wymiany", "");
    let pass = adw::PasswordEntryRow::builder().title("Hasło szyfrowania (min. 8 znaków)").visible(false).build();
    let (f, a, p) = (form.clone(), apply.clone(), pass.clone());
    switch(&extra, "Zaszyfruj dysk (LUKS)", "Hasło podajesz przy każdym uruchomieniu", false, move |v| {
        f.borrow_mut().encrypt = v;
        p.set_visible(v);
        a();
    });
    let (f, a) = (form.clone(), apply.clone());
    pass.connect_changed(move |r| {
        f.borrow_mut().passphrase = r.text().into();
        a();
    });
    extra.add(&pass);
    let swap = adw::SpinRow::with_range(0.0, 64.0, 1.0);
    swap.set_title("Plik wymiany (GB)");
    swap.set_value(4.0);
    let (f, a) = (form.clone(), apply.clone());
    swap.connect_value_notify(move |r| {
        f.borrow_mut().swap_gb = r.value() as u32;
        a();
    });
    extra.add(&swap);

    for g in [&mode, &simple, &manual, &extra] {
        body.append(g);
    }
    let mapped = Cell::new(false);
    body.connect_map(move |_| {
        if !mapped.replace(true) {
            reload();
        }
    });
    scrolled(&body)
}

fn page_summary(ui: &Rc<Ui>) -> gtk::ScrolledWindow {
    let body = column();
    // Potwierdzenie nad szczegółami, żeby było widoczne bez przewijania.
    body.append(&ui.confirm);
    body.append(&ui.summary);
    scrolled(&body)
}

fn fill_summary(ui: &Ui) {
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
    let sections: [(&str, Vec<(&str, String)>); 3] = [
        ("Dysk", vec![
            ("Miejsce instalacji", disk),
            ("Szyfrowanie", if cfg.disk.passphrase().is_some() { "tak, hasło przy każdym starcie".into() } else { "nie".into() }),
            ("Plik wymiany", format!("{} GB", cfg.disk.swap_gb())),
        ]),
        ("Komputer", vec![
            ("Konto", format!("{} na komputerze {}", cfg.user.name, cfg.hostname)),
            ("Język, klawiatura, strefa", format!("{}, {}, {}", cfg.locale, cfg.keyboard, cfg.timezone)),
        ]),
        ("Programy", vec![
            ("Pulpit", c.desktop(&cfg.desktop).map_or("?".into(), |d| d.name.clone())),
            ("Sterowniki NVIDIA", if cfg.nvidia { "tak".into() } else { "nie".into() }),
            ("Zgodność", names(&cfg.compat, &|i| c.compat(i).map(|x| x.name.clone()))),
            ("Aplikacje", names(&cfg.apps, &|i| c.app(i).map(|x| x.name.clone()))),
            ("Rozmiar", format!("około {} do pobrania, {} na dysku", human(size.download), human(size.disk))),
        ]),
    ];
    for (title, rows) in sections {
        let g = group(title, "");
        for (name, value) in rows {
            g.add(&adw::ActionRow::builder().title(name).subtitle(gtk::glib::markup_escape_text(&value)).css_classes(["property"]).build());
        }
        ui.summary.append(&g);
    }
}

fn install(ui: &Rc<Ui>) {
    let view = TaskView::new();
    let holder = ui.stack.child_by_name("8").and_downcast::<gtk::Box>().expect("strona instalacji");
    while let Some(child) = holder.first_child() {
        holder.remove(&child);
    }
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    buttons.set_halign(gtk::Align::Center);
    view.root.append(&buttons);
    holder.append(&scrolled(&view.root));
    view.set_step("Rozpoczynanie…", 0.0);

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
                            view.set_step(v["title"].as_str().unwrap_or(""), fraction);
                            // Pobieranie, potem cierpliwe czekanie, potem budowanie wieży.
                            let next = if fraction < 0.35 { 0 } else if fraction < 0.62 { 1 } else { 2 };
                            if next != stage {
                                stage = next;
                                if next == 1 {
                                    say(&ui, "wait", "Prosimy o cierpliwość. Poczekam z Tobą.");
                                } else {
                                    say(&ui, "tower", "Układam system, klocek po klocku.");
                                }
                            }
                        }
                        Some("log") => view.log(v["line"].as_str().unwrap_or("")),
                        Some("error") => failed = v["message"].as_str().map(str::to_string),
                        Some("done") => {}
                        _ => view.log(&line),
                    }
                }
                Event::Exit(ok) => {
                    if ok {
                        say(&ui, "party", "Gotowe! Udało się.");
                        view.set_step(if ui.live { "Gotowe! Wyjmij pendrive i uruchom ponownie." } else { "Tryb na sucho zakończony: nic nie zostało zmienione." }, 1.0);
                        let b = gtk::Button::builder().label(if ui.live { "Uruchom ponownie" } else { "Zamknij" }).css_classes(["suggested-action", "pill"]).build();
                        let ui = ui.clone();
                        b.connect_clicked(move |b| {
                            if ui.live {
                                let _ = std::process::Command::new("systemctl").arg("reboot").spawn();
                            } else if let Some(w) = b.root().and_downcast::<gtk::Window>() {
                                w.close();
                            }
                        });
                        buttons.append(&b);
                    } else {
                        say(&ui, "error", "Coś poszło nie tak. Zajrzyj w szczegóły.");
                        let message = failed.take().unwrap_or_else(|| "Nie udało się uruchomić instalatora.".into());
                        view.set_step(&format!("Instalacja przerwana: {message}"), 0.0);
                        view.log(&message);
                        let b = gtk::Button::with_label("Wróć do podsumowania");
                        let ui = ui.clone();
                        b.connect_clicked(move |_| show(&ui, 7));
                        buttons.append(&b);
                    }
                }
            }
        }
    });
}
