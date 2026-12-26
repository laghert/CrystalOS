//! Okno instalatora: stan, przechodzenie między ekranami i to, co mówi Aksel.

use crate::theme::Theme;
use crate::widgets::{label, row};
use crate::zywy::{Mood, Zywy};
use crate::{pages, system, theme};
use adw::prelude::*;
use crystalos_core::catalog::Catalog;
use crystalos_core::config::{Disk, InstallConfig, User};
use crystalos_core::size::{estimate, human};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Ui {
    pub live: bool,
    pub catalog: Catalog,
    pub cfg: RefCell<InstallConfig>,
    pub win: adw::ApplicationWindow,
    pub stage: gtk::Overlay,
    /// Miejsce na układ bieżącego motywu.
    pub shell: gtk::Box,
    /// Warstwa nad układem, skalowana razem z nim (gry).
    pub layer: gtk::Overlay,
    pub theme: Cell<Theme>,
    pub size: gtk::Label,
    pub error: gtk::Label,
    pub stack: gtk::Stack,
    pub title: gtk::Label,
    pub subtitle: gtk::Label,
    /// Wiersze etapów (z nazwami) i kropki; motyw wybiera, których użyć.
    pub steps: Vec<gtk::Box>,
    pub dots: Vec<gtk::Box>,
    pub zywy: Zywy,
    pub bubble: gtk::Label,
    pub back: gtk::Button,
    pub next: gtk::Button,
    pub themes: gtk::Button,
    pub games: gtk::Button,
    pub page: Cell<usize>,
    /// Postęp instalacji: w treści i w bocznym panelu motywu XP.
    pub step_label: gtk::Label,
    pub bar: gtk::ProgressBar,
    pub side_step: gtk::Label,
    pub side_bar: gtk::ProgressBar,
    pub eta: gtk::Label,
    pub tip_title: gtk::Label,
    pub tip_body: gtk::Label,
    /// Etapy motywów retro (wiersz, od, do) i gdzie jesteśmy: numer strony plus postęp.
    pub phases: RefCell<Vec<(gtk::Box, f64, f64)>>,
    pub position: Cell<f64>,
    /// Okienko motywu XP, które na stronie instalacji znika (został sam tekst).
    pub frame: RefCell<Option<(gtk::Box, gtk::Widget)>>,
    pub password2: gtk::Entry,
    pub advanced: Cell<bool>,
    pub confirm: gtk::CheckButton,
    pub summary: gtk::Box,
    pub disk_size_mb: Cell<u64>,
    /// Dwa kroki strony dysku: „jak” i „gdzie”.
    pub disk_steps: gtk::Stack,
    pub disk_art: gtk::DrawingArea,
    /// Krótka rada pod treścią ekranu i jej ramka (znika w czasie instalacji).
    pub hint: gtk::Label,
    pub hint_box: gtk::Box,
    /// Ile razy z rzędu kliknięto Aksela (ukryte gry).
    pokes: Cell<u32>,
}

/// Tytuł, podtytuł, nazwa etapu, ikona, kolor.
pub const PAGES: [(&str, &str, &str, &str, &str); 9] = [
    ("Cześć!", "Wybierz język. Klawiaturę i strefę ustawisz niżej.", "Język i region", "preferences-desktop-locale-symbolic", "blue"),
    ("Sieć", "Instalator pobierze system z internetu.", "Sieć", "network-wireless-symbolic", "teal"),
    ("Twoje konto", "Tym hasłem odblokujesz komputer.", "Konto", "avatar-default-symbolic", "indigo"),
    ("Pulpit", "Wygląd i sposób obsługi komputera.", "Pulpit", "video-display-symbolic", "purple"),
    ("Sterowniki i zgodność", "Kodeki i sterowniki Wi-Fi są już w systemie.", "Sterowniki", "application-x-firmware-symbolic", "slate"),
    ("Dysk", "Gdzie zainstalować system.", "Dysk", "drive-harddisk-symbolic", "green"),
    ("Aplikacje", "Pliki, wideo, terminal i sklep z aplikacjami już są w systemie.", "Aplikacje", "view-app-grid-symbolic", "pink"),
    ("Podsumowanie", "Po „Zainstaluj” dysk zostanie skasowany.", "Podsumowanie", "view-list-symbolic", "orange"),
    ("Instalacja", "Możesz zostawić komputer. Nie wyłączaj go.", "Instalacja", "folder-download-symbolic", "blue"),
];

/// Rada dla początkującego pod każdym ekranem.
const HINTS: [&str; 9] = [
    "Język, klawiaturę i strefę czasową zmienisz później w Ustawieniach.",
    "Kabel sieciowy jest najpewniejszy. Do pobrania jest kilka gigabajtów.",
    "Hasło chroni komputer i jest potrzebne przy instalowaniu programów.",
    "Pulpit decyduje o wyglądzie i obsłudze. CrystalDE to domyślny wybór.",
    "Jeśli nie wiesz, czego potrzebujesz, zostaw jak jest. Resztę dołożysz później.",
    "Zanim wyczyścisz dysk, skopiuj ważne pliki w bezpieczne miejsce.",
    "Nic nie musisz zaznaczać. Każdy program doinstalujesz później w sklepie LStore.",
    "Po kliknięciu „Zainstaluj” nie da się cofnąć zmian na dysku.",
    "Laptop podłącz do zasilania i nie zamykaj pokrywy.",
];

/// Co Aksel robi i mówi na kolejnych stronach.
const MOODS: [(Mood, &str); 9] = [
    (Mood::Wave, "Cześć! Jestem Aksel.\nPomogę Ci się rozgościć."),
    (Mood::Listen, "Nasłuchuję sieci…"),
    (Mood::Card, "Jak masz na imię?"),
    (Mood::Think, "Który pulpit wybierasz?"),
    (Mood::Think, "Sprawdzę, czy coś trzeba dołożyć."),
    (Mood::Measure, "Zmierzę Twój dysk."),
    (Mood::Happy, "Co jeszcze zainstalować?"),
    (Mood::Serious, "Przeczytaj uważnie, zanim zainstalujesz."),
    (Mood::Fetch, "Pobieram pliki z serwera."),
];

pub fn say(ui: &Ui, mood: Mood, text: &str) {
    ui.zywy.set_mood(mood);
    ui.bubble.set_label(text);
}

pub fn refresh_size(ui: &Ui) {
    let s = estimate(&ui.catalog, &ui.cfg.borrow());
    ui.size.set_label(&format!("Pobranie ~{}  •  Na dysku ~{}", human(s.download), human(s.disk)));
}

pub fn set_error(ui: &Ui, text: &str) {
    ui.error.set_label(text);
    ui.error.set_visible(!text.is_empty());
}

fn step_row(i: usize) -> gtk::Box {
    let (_, _, name, icon, colour) = PAGES[i];
    let b = gtk::Box::builder().spacing(11).css_classes(["c-step"]).build();
    b.append(&crate::widgets::tile(icon, colour));
    let text = label(name, "c-step-name");
    text.set_hexpand(true);
    text.set_wrap(false);
    b.append(&text);
    let done = gtk::Image::from_icon_name("object-select-symbolic");
    done.add_css_class("c-done");
    b.append(&done);
    b
}

pub fn build(app: &adw::Application, live: bool) {
    let catalog = Catalog::builtin();
    // Zrzuty ekranu i przeglądanie stron bez klikania; tylko „na sucho”.
    let env = |name: &str| (!live).then(|| std::env::var(name).ok()).flatten();
    let demo: Option<usize> = env("CRYSTALOS_PAGE").and_then(|p| p.parse().ok());
    let start_theme = env("CRYSTALOS_MOTYW").and_then(|n| Theme::parse(&n)).unwrap_or_default();
    let mut cfg = InstallConfig {
        locale: pages::LOCALES[0].1.into(),
        keyboard: pages::LAYOUTS[0].1.into(),
        timezone: system::timezone(),
        hostname: "crystal".into(),
        user: User { name: String::new(), full_name: String::new(), password: String::new(), admin: true, autologin: false },
        desktop: catalog.desktop[0].id.clone(),
        nvidia: system::has_nvidia(),
        compat: vec!["appimage".into()],
        apps: catalog.app.iter().filter(|a| a.id == "firefox").map(|a| a.id.clone()).collect(),
        disk: Disk::Auto { device: String::new(), passphrase: None, swap_gb: 4 },
    };
    if demo.is_some() {
        cfg.user = User { name: "ola".into(), full_name: "Ola".into(), password: "przykladowe".into(), admin: true, autologin: false };
        cfg.disk = Disk::Auto { device: "/dev/vda".into(), passphrase: None, swap_gb: 4 };
    }
    let stage = gtk::Overlay::new();
    let win = adw::ApplicationWindow::builder().application(app).title("Instalator CrystalOS").content(&stage).default_width(1280).default_height(800).width_request(360).height_request(300).build();
    let ui = Rc::new(Ui {
        live,
        catalog,
        cfg: RefCell::new(cfg),
        win: win.clone(),
        stage: stage.clone(),
        shell: gtk::Box::new(gtk::Orientation::Vertical, 0),
        layer: gtk::Overlay::new(),
        theme: Cell::new(start_theme),
        size: gtk::Label::builder().css_classes(["c-size"]).valign(gtk::Align::Center).build(),
        error: gtk::Label::builder().css_classes(["c-error"]).wrap(true).xalign(0.0).visible(false).build(),
        stack: gtk::Stack::builder().vexpand(true).hexpand(true).transition_type(gtk::StackTransitionType::Crossfade).transition_duration(150).build(),
        title: label("", "c-page-title"),
        subtitle: label("", "c-subtitle"),
        steps: (0..PAGES.len()).map(step_row).collect(),
        dots: PAGES.iter().map(|p| gtk::Box::builder().css_classes(["c-dot"]).valign(gtk::Align::Center).tooltip_text(p.2).build()).collect(),
        zywy: Zywy::new(),
        bubble: gtk::Label::builder().wrap(true).max_width_chars(28).justify(gtk::Justification::Center).css_classes(["c-bubble"]).build(),
        back: gtk::Button::builder().label("Wstecz").css_classes(["c-button"]).build(),
        next: gtk::Button::builder().label("Dalej").css_classes(["c-button", "go"]).build(),
        themes: gtk::Button::builder().css_classes(["c-button"]).valign(gtk::Align::Center).tooltip_text("Następny motyw").build(),
        games: gtk::Button::builder().label("Zagraj, żeby umilić czekanie").css_classes(["c-button"]).halign(gtk::Align::Start).build(),
        page: Cell::new(0),
        step_label: label("", "c-title"),
        bar: gtk::ProgressBar::builder().css_classes(["c-progress"]).show_text(true).build(),
        side_step: label("", "c-side-step"),
        side_bar: gtk::ProgressBar::builder().css_classes(["c-progress"]).build(),
        eta: label("zależy od łącza", "c-eta"),
        tip_title: label("", "c-tip-title"),
        tip_body: label("", "c-tip-body"),
        phases: RefCell::default(),
        position: Cell::new(0.0),
        frame: RefCell::default(),
        password2: crate::widgets::entry("", "Wpisz jeszcze raz"),
        advanced: Cell::new(false),
        confirm: gtk::CheckButton::builder().label("Rozumiem, że dane na wybranych partycjach zostaną skasowane").css_classes(["c-confirm"]).build(),
        summary: crate::widgets::column(10),
        disk_size_mb: Cell::new(0),
        disk_steps: gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(150).build(),
        disk_art: gtk::DrawingArea::new(),
        hint: label("", "c-hint-text"),
        hint_box: gtk::Box::builder().spacing(12).css_classes(["c-hint"]).build(),
        pokes: Cell::new(0),
    });

    let bulb = gtk::Image::from_icon_name("dialog-information-symbolic");
    bulb.set_pixel_size(24);
    bulb.set_valign(gtk::Align::Center);
    ui.hint.set_hexpand(true);
    ui.hint_box.append(&bulb);
    ui.hint_box.append(&ui.hint);
    for (i, page) in pages::all(&ui).into_iter().enumerate() {
        ui.stack.add_named(&page, Some(&i.to_string()));
    }
    let u = ui.clone();
    ui.themes.connect_clicked(move |_| {
        theme::apply(&u, u.theme.get().next());
        say(&u, Mood::Happy, "Nowe wdzianko! Jak wyglądam?");
    });

    let click = gtk::GestureClick::new();
    let u = ui.clone();
    click.connect_released(move |_, _, _, _| {
        u.pokes.set(u.pokes.get() + 1);
        if u.pokes.get() >= 5 {
            u.pokes.set(0);
            crate::gry::open(&u);
        } else {
            say(&u, Mood::Happy, "Hihi! To łaskocze!");
        }
    });
    ui.zywy.add_controller(click);
    let u = ui.clone();
    ui.games.connect_clicked(move |_| crate::gry::open(&u));

    stage.set_child(Some(&gtk::Box::new(gtk::Orientation::Vertical, 0)));
    ui.layer.set_child(Some(&ui.shell));
    stage.add_overlay(&crate::skala::Skala::new(&ui.layer));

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

    let u = ui.clone();
    ui.back.connect_clicked(move |_| {
        if u.page.get() == 5 && u.disk_steps.visible_child_name().as_deref() == Some("where") {
            disk_step(&u, false);
        } else {
            show(&u, u.page.get().saturating_sub(1));
        }
    });
    let u = ui.clone();
    ui.next.connect_clicked(move |_| advance(&u));

    theme::apply(&ui, start_theme);
    // Ruch myszką gdziekolwiek budzi Aksela.
    let motion = gtk::EventControllerMotion::new();
    let u = ui.clone();
    motion.connect_motion(move |_, _, _| u.zywy.wake());
    win.add_controller(motion);
    refresh_size(&ui);
    let start = demo.unwrap_or(0).min(PAGES.len() - 1);
    show(&ui, start);
    if env("CRYSTALOS_SUB").is_some() {
        disk_step(&ui, true);
    }
    win.fullscreen();
    win.present();
    if start == 8 {
        pages::install(&ui);
    }
    if env("CRYSTALOS_GRY").is_some() {
        crate::gry::open(&ui);
    }
}

pub fn show(ui: &Rc<Ui>, page: usize) {
    let before = ui.page.replace(page);
    set_error(ui, "");
    ui.stack.set_visible_child_name(&page.to_string());
    let (title, subtitle, ..) = PAGES[page];
    ui.title.set_label(title);
    ui.subtitle.set_label(subtitle);
    for (i, (step, dot)) in ui.steps.iter().zip(&ui.dots).enumerate() {
        for w in [step, dot] {
            for class in ["done", "current", "later"] {
                w.remove_css_class(class);
            }
            w.add_css_class(match i.cmp(&page) {
                std::cmp::Ordering::Less => "done",
                std::cmp::Ordering::Equal => "current",
                std::cmp::Ordering::Greater => "later",
            });
        }
    }
    ui.position.set(page as f64);
    mark_phases(ui);
    relabel(ui);
    ui.hint.set_label(HINTS[page]);
    // Na gęstych ekranach rada zabierałaby miejsce treści.
    let place = page == 5 && ui.disk_steps.visible_child_name().as_deref() == Some("where");
    ui.hint_box.set_visible(page == 0 || (page == 5 && !place));
    let (mood, text) = MOODS[page];
    say(ui, mood, text);
    if page == 5 {
        // Z dalszych stron wraca się od razu do wyboru dysku.
        disk_step(ui, before > 5);
    }
    ui.back.set_visible(page > 0 && page < 8);
    ui.next.set_visible(page < 8);
    ui.size.set_visible(page < 8);
    if page == 7 {
        ui.confirm.set_active(false);
        pages::fill_summary(ui);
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

/// Podpisy przycisków i ramka zależą od motywu i strony.
pub fn relabel(ui: &Ui) {
    let page = ui.page.get();
    let retro = matches!(ui.theme.get(), Theme::Win9x | Theme::Xp);
    ui.back.set_label(if retro { "< Wstecz" } else { "Wstecz" });
    ui.next.set_label(match (page == 7, retro) {
        (true, false) => "Zainstaluj",
        (true, true) => "Zainstaluj >",
        (false, false) => "Dalej",
        (false, true) => "Dalej >",
    });
    if let Some((dialog, titlebar)) = ui.frame.borrow().as_ref() {
        titlebar.set_visible(page != 8);
        if page == 8 {
            dialog.add_css_class("bare");
        } else {
            dialog.remove_css_class("bare");
        }
    }
}

/// Zaznacza zrobione i bieżący etap na liście motywów retro.
pub fn mark_phases(ui: &Ui) {
    let at = ui.position.get();
    for (row, from, to) in ui.phases.borrow().iter() {
        for class in ["done", "current", "later"] {
            row.remove_css_class(class);
        }
        row.add_css_class(if at >= *to { "done" } else if at >= *from { "current" } else { "later" });
    }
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
        3 if !crate::desktop::PUBLISHED.contains(&cfg.desktop.as_str()) => Err("Obraz tego pulpitu nie jest jeszcze publikowany. Wybierz CrystalDE, żeby przejść dalej.".into()),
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

/// Przełącza stronę dysku między pytaniem „jak” a wyborem „gdzie”.
pub fn disk_step(ui: &Ui, place: bool) {
    ui.disk_steps.set_visible_child_name(if place { "where" } else { "how" });
    set_error(ui, "");
    ui.hint_box.set_visible(!place);
    ui.subtitle.set_label(match (place, ui.advanced.get()) {
        (false, _) => "Jak chcesz zainstalować CrystalOS?",
        (true, false) => "Na którym dysku zainstalować?",
        (true, true) => "Przygotuj partycje i wskaż, do czego służą.",
    });
}

fn advance(ui: &Rc<Ui>) {
    let page = ui.page.get();
    if page == 5 && ui.disk_steps.visible_child_name().as_deref() == Some("how") {
        disk_step(ui, true);
        return;
    }
    if let Err(e) = check_page(ui, page) {
        set_error(ui, &e);
        say(ui, Mood::Error, "Ojej, coś tu nie gra.");
        return;
    }
    show(ui, page + 1);
    if page == 7 {
        pages::install(ui);
    }
}

/// Pasek przycisków na dole, wspólny dla motywów.
pub fn nav(ui: &Ui) -> gtk::Box {
    let bar = row(12);
    bar.add_css_class("c-nav");
    bar.append(&ui.themes);
    bar.append(&ui.back);
    bar.append(&gtk::Box::builder().hexpand(true).build());
    bar.append(&ui.size);
    bar.append(&ui.next);
    bar
}
