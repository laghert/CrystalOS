//! Okno instalatora: stan, przechodzenie między ekranami i to, co mówi Aksel.

use crate::i18n::{self, message, size, tr, trf};
use crate::theme::Theme;
use crate::widgets::{column, label, row};
use crate::zywy::{Mood, Zywy};
use crate::{pages, system, theme};
use gtk::prelude::*;
use crystalos_core::catalog::Catalog;
use crystalos_core::config::{Disk, InstallConfig, User};
use crystalos_core::size::estimate;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Ui {
    pub live: bool,
    pub catalog: Catalog,
    pub cfg: RefCell<InstallConfig>,
    pub win: gtk::ApplicationWindow,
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
    pub themes: gtk::MenuButton,
    /// Ogonek dymka Aksela.
    pub tail: gtk::DrawingArea,
    /// Chwilowa zmiana rozmiaru po zaznaczeniu czegoś i ostatnio pokazane wartości.
    pub delta: gtk::Label,
    sizes: Cell<(u64, u64)>,
    /// Numer ostatniego przeliczania rozmiaru, żeby starsze się zatrzymało.
    counting: Cell<u32>,
    /// Przesuwane podświetlenie etapu (tylko w motywie na Calcite).
    pub indicator: RefCell<Option<calcite::indicator::IndicatorBox>>,
    /// Model wybranego dysku, do ostrzeżeń przed skasowaniem.
    pub disk_name: RefCell<String>,
    pub danger: gtk::Label,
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
    /// Trzeci krok: pliki z Windowsa.
    pub files: RefCell<pages::Files>,
    pub files_box: gtk::Box,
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
    "W instalatorze Alt+Shift przełącza klawiaturę: PL → US → DE → UA. Sprawdź ją w polu testowym.",
    "Kabel sieciowy jest najpewniejszy. Do pobrania jest kilka gigabajtów.",
    "Hasło chroni komputer i jest potrzebne przy instalowaniu programów.",
    "Pulpit decyduje o wyglądzie i obsłudze. CrystalDE to domyślny wybór.",
    "Jeśli nie wiesz, czego potrzebujesz, zostaw jak jest. Resztę dołożysz później.",
    "Swoje stare pliki przeniesiesz w następnym kroku. Na kopię przyda się dysk USB.",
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

/// Dymek Aksela. Na zwykłych ekranach milczy, żeby nie powtarzać tego, co już mówi nagłówek.
fn show_bubble(ui: &Ui, on: bool) {
    let opacity = if on { 1.0 } else { 0.0 };
    ui.bubble.set_opacity(opacity);
    ui.tail.set_opacity(opacity);
}

pub fn say(ui: &Ui, mood: Mood, text: &str) {
    ui.zywy.set_mood(mood);
    // Odezwanie się w trakcie (błąd, odpowiedź na kliknięcie) zawsze widać.
    show_bubble(ui, true);
    ui.bubble.set_label(&wrapped(text, 22));
}

/// Łamie zdanie na krótkie wiersze: sam `Label` przy grubej czcionce potrafi rozepchnąć pasek.
fn wrapped(text: &str, width: usize) -> String {
    let mut out = String::new();
    for paragraph in text.split('\n') {
        if !out.is_empty() {
            out.push('\n');
        }
        let mut line = 0;
        for word in paragraph.split_whitespace() {
            let length = word.chars().count();
            if line > 0 && line + 1 + length > width {
                out.push('\n');
                line = 0;
            } else if line > 0 {
                out.push(' ');
                line += 1;
            }
            out.push_str(word);
            line += length;
        }
    }
    out
}

fn size_text(download: u64, disk: u64) -> String {
    trf("Pobranie ~{down}  •  Na dysku ~{disk}", &[("down", &size(download)), ("disk", &size(disk))])
}

/// Przelicza rozmiary w stopce; zmianę pokazuje jako płynne liczenie i krótkie „+120 MB”.
pub fn refresh_size(ui: &Rc<Ui>) {
    let s = estimate(&ui.catalog, &ui.cfg.borrow());
    let (download, disk) = ui.sizes.replace((s.download, s.disk));
    if download == 0 || (download, disk) == (s.download, s.disk) {
        ui.size.set_label(&size_text(s.download, s.disk));
        return;
    }
    let change = s.download as i64 - download as i64;
    if change != 0 {
        ui.delta.set_label(&format!("{}{}", if change > 0 { "+" } else { "−" }, size(change.unsigned_abs())));
        ui.delta.set_visible(true);
        // Zdjęcie i ponowne dodanie klasy uruchamia animację od początku.
        ui.size.remove_css_class("pulse");
        let size = ui.size.clone();
        gtk::glib::idle_add_local_once(move || size.add_css_class("pulse"));
        let u = ui.clone();
        let shown = ui.delta.label();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(1800), move || {
            // Nowsza zmiana ma swój własny czas.
            if u.delta.label() == shown {
                u.delta.set_visible(false);
            }
        });
    }
    let mix = move |a: u64, b: u64, t: f64| (a as f64 + (b as f64 - a as f64) * t).round() as u64;
    let run = ui.counting.get() + 1;
    ui.counting.set(run);
    let (u, start) = (ui.clone(), Cell::new(None));
    ui.size.add_tick_callback(move |label, clock| {
        if u.counting.get() != run {
            return gtk::glib::ControlFlow::Break;
        }
        let now = clock.frame_time();
        let t = ((now - start.get().unwrap_or(now)) as f64 / 350_000.0).min(1.0);
        start.set(start.get().or(Some(now)));
        // Szybki start i łagodne wyhamowanie.
        let eased = 1.0 - (1.0 - t).powi(3);
        label.set_label(&size_text(mix(download, s.download, eased), mix(disk, s.disk, eased)));
        if t < 1.0 { gtk::glib::ControlFlow::Continue } else { gtk::glib::ControlFlow::Break }
    });
}

/// Kliknięcie w ukończony etap wraca prosto do niego.
pub fn jump_on_click(ui: &Rc<Ui>, row: &gtk::Box, page: usize) {
    // Ten sam wiersz trafia do kolejnych motywów, a gest wystarczy jeden.
    if row.has_css_class("c-jump") {
        return;
    }
    row.add_css_class("c-jump");
    let click = gtk::GestureClick::new();
    let u = ui.clone();
    click.connect_released(move |_, _, _, _| {
        if page < u.page.get() && u.page.get() < 8 {
            show(&u, page);
        }
    });
    row.add_controller(click);
}

/// Lista wszystkich motywów pod przyciskiem z paletą.
fn themes_menu(ui: &Rc<Ui>) {
    let list = column(4);
    let popover = gtk::Popover::builder().child(&list).build();
    let mut first: Option<gtk::CheckButton> = None;
    for (theme, _, name) in Theme::ALL {
        let button = gtk::CheckButton::builder().label(tr(name)).active(theme == ui.theme.get()).build();
        button.set_group(first.as_ref());
        first.get_or_insert_with(|| button.clone());
        let (u, popover) = (ui.clone(), popover.clone());
        button.connect_toggled(move |b| {
            if b.is_active() {
                popover.popdown();
                theme::apply(&u, theme);
                say(&u, Mood::Happy, tr("Nowe wdzianko! Jak wyglądam?"));
            }
        });
        list.append(&button);
    }
    ui.themes.set_popover(Some(&popover));
    ui.themes.update_property(&[gtk::accessible::Property::Label(tr("Motyw"))]);
}

fn tail() -> gtk::DrawingArea {
    let tail = gtk::DrawingArea::builder().content_width(24).content_height(11).halign(gtk::Align::Center).css_classes(["c-tail"]).build();
    tail.set_accessible_role(gtk::AccessibleRole::Presentation);
    tail
}

/// Trójkącik pod dymkiem, w kolorach dymka danego motywu.
fn draw_tail(cr: &gtk::cairo::Context, theme: Theme, w: f64, h: f64) {
    let (fill, line, width) = match theme {
        Theme::Crystal => ((1.0, 1.0, 1.0, 0.10), (1.0, 1.0, 1.0, 0.10), 1.0),
        Theme::Aqua => ((1.0, 1.0, 1.0, 1.0), (0.165, 0.06, 0.36, 1.0), 4.0),
        Theme::Xp => ((1.0, 1.0, 0.882, 1.0), (0.0, 0.0, 0.0, 1.0), 1.0),
        // W oryginale z 1998 Aksel mówi samym tekstem.
        Theme::Win9x => return,
    };
    cr.move_to(3.0, 0.0);
    cr.line_to(w / 2.0, h - width);
    cr.line_to(w - 3.0, 0.0);
    cr.set_source_rgba(fill.0, fill.1, fill.2, fill.3);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(line.0, line.1, line.2, line.3);
    cr.set_line_width(width);
    let _ = cr.stroke();
}

pub fn set_error(ui: &Ui, text: &str) {
    ui.error.set_label(text);
    ui.error.set_visible(!text.is_empty());
}

fn step_row(i: usize) -> gtk::Box {
    let (_, _, name, icon, colour) = PAGES[i];
    let b = gtk::Box::builder().spacing(11).css_classes(["c-step"]).build();
    b.append(&crate::widgets::tile(icon, colour));
    let text = label(tr(name), "c-step-name");
    text.set_hexpand(true);
    text.set_wrap(false);
    b.append(&text);
    let done = gtk::Image::from_icon_name("object-select-symbolic");
    done.add_css_class("c-done");
    b.append(&done);
    b
}

pub fn build(app: &gtk::Application, live: bool) {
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
        transfer: None,
    };
    if demo.is_some() {
        cfg.user = User { name: "ola".into(), full_name: "Ola".into(), password: "przykladowe".into(), admin: true, autologin: false };
        cfg.disk = Disk::Auto { device: "/dev/vda".into(), passphrase: None, swap_gb: 4 };
    }
    if let Some(locale) = env("CRYSTALOS_JEZYK").and_then(|j| pages::LOCALES.iter().find(|l| l.1.starts_with(&j)).filter(|_| !j.is_empty())) {
        cfg.locale = locale.1.into();
    }
    i18n::set(&cfg.locale);
    let win = gtk::ApplicationWindow::builder().application(app).default_width(1280).default_height(800).width_request(360).height_request(300).build();
    let ui = assemble(win.clone(), live, cfg, start_theme);
    let start = demo.unwrap_or(0).min(PAGES.len() - 1);
    show(&ui, start);
    if let Some(sub) = env("CRYSTALOS_SUB") {
        disk_step(&ui, if sub == "files" { "files" } else { "where" });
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

/// Zmiana języka: całe wnętrze okna budowane od nowa, ustawienia zostają.
pub fn retranslate(ui: &Ui, reply: &'static str) {
    i18n::set(&ui.cfg.borrow().locale);
    let (win, live, cfg, theme) = (ui.win.clone(), ui.live, ui.cfg.borrow().clone(), ui.theme.get());
    // Poza obsługą kliknięcia, które należy do usuwanego kafla.
    gtk::glib::idle_add_local_once(move || {
        let ui = assemble(win, live, cfg, theme);
        show(&ui, 0);
        say(&ui, Mood::Happy, reply);
    });
}

fn assemble(win: gtk::ApplicationWindow, live: bool, cfg: InstallConfig, start_theme: Theme) -> Rc<Ui> {
    let catalog = Catalog::builtin();
    let stage = gtk::Overlay::new();
    win.set_title(Some(tr("Instalator CrystalOS")));
    win.set_child(Some(&stage));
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
        dots: PAGES.iter().map(|p| gtk::Box::builder().css_classes(["c-dot"]).valign(gtk::Align::Center).tooltip_text(tr(p.2)).build()).collect(),
        zywy: Zywy::new(),
        bubble: gtk::Label::builder().wrap(true).max_width_chars(28).justify(gtk::Justification::Center).css_classes(["c-bubble"]).build(),
        back: gtk::Button::builder().label(tr("Wstecz")).css_classes(["c-button"]).build(),
        next: gtk::Button::builder().label(tr("Dalej")).css_classes(["c-button", "go"]).build(),
        themes: gtk::MenuButton::builder().icon_name("color-select-symbolic").css_classes(["c-drop", "c-themes"]).valign(gtk::Align::Center).direction(gtk::ArrowType::Up).build(),
        tail: tail(),
        delta: gtk::Label::builder().css_classes(["c-delta"]).valign(gtk::Align::Center).visible(false).build(),
        sizes: Cell::default(),
        counting: Cell::new(0),
        indicator: RefCell::default(),
        disk_name: RefCell::default(),
        danger: label("", "c-danger"),
        games: gtk::Button::builder().label(tr("Zagraj, żeby umilić czekanie")).css_classes(["c-button"]).halign(gtk::Align::Start).build(),
        page: Cell::new(0),
        step_label: label("", "c-title"),
        bar: gtk::ProgressBar::builder().css_classes(["c-progress"]).show_text(true).build(),
        side_step: gtk::Label::builder().wrap(true).xalign(0.0).visible(false).css_classes(["c-side-step"]).build(),
        side_bar: gtk::ProgressBar::builder().css_classes(["c-progress"]).visible(false).build(),
        eta: label(tr("zależy od łącza"), "c-eta"),
        tip_title: label("", "c-tip-title"),
        tip_body: label("", "c-tip-body"),
        phases: RefCell::default(),
        position: Cell::new(0.0),
        frame: RefCell::default(),
        password2: crate::widgets::entry("", tr("Wpisz jeszcze raz")),
        advanced: Cell::new(false),
        confirm: gtk::CheckButton::builder().label(tr("Rozumiem, że dane na wybranych partycjach zostaną skasowane")).css_classes(["c-confirm"]).build(),
        summary: crate::widgets::column(10),
        disk_size_mb: Cell::new(0),
        disk_steps: gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(150).build(),
        disk_art: gtk::DrawingArea::new(),
        files: RefCell::default(),
        files_box: crate::widgets::column(10),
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
    themes_menu(&ui);
    let u = ui.clone();
    ui.tail.set_draw_func(move |_, cr, w, h| draw_tail(cr, u.theme.get(), f64::from(w), f64::from(h)));
    for (i, step) in ui.steps.iter().enumerate() {
        jump_on_click(&ui, step, i);
    }

    let click = gtk::GestureClick::new();
    let u = ui.clone();
    click.connect_released(move |_, _, _, _| {
        u.pokes.set(u.pokes.get() + 1);
        if u.pokes.get() >= 5 {
            u.pokes.set(0);
            crate::gry::open(&u);
        } else {
            say(&u, Mood::Happy, tr("Hihi! To łaskocze!"));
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
                if button.is_visible() && button.is_sensitive() {
                    button.emit_clicked();
                }
                gtk::glib::Propagation::Stop
            })),
        ));
    }
    stage.add_controller(keys);

    let u = ui.clone();
    ui.back.connect_clicked(move |_| {
        match (u.page.get(), u.disk_steps.visible_child_name().as_deref()) {
            (5, Some("where")) => disk_step(&u, "how"),
            (5, Some("files")) => disk_step(&u, "where"),
            (page, _) => show(&u, page.saturating_sub(1)),
        }
    });
    let u = ui.clone();
    ui.next.connect_clicked(move |_| advance(&u));

    theme::apply(&ui, start_theme);
    // Ruch myszką gdziekolwiek budzi Aksela.
    let motion = gtk::EventControllerMotion::new();
    let u = ui.clone();
    motion.connect_motion(move |_, _, _| u.zywy.wake());
    stage.add_controller(motion);
    refresh_size(&ui);
    ui
}

pub fn show(ui: &Rc<Ui>, page: usize) {
    let before = ui.page.replace(page);
    set_error(ui, "");
    ui.stack.set_visible_child_name(&page.to_string());
    let (title, subtitle, ..) = PAGES[page];
    ui.title.set_label(tr(title));
    ui.subtitle.set_label(tr(subtitle));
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
    if let Some(indicator) = ui.indicator.borrow().as_ref() {
        indicator.select(ui.steps.get(page).map(Cast::upcast_ref));
    }
    mark_phases(ui);
    relabel(ui);
    ui.hint.set_label(tr(HINTS[page]));
    // Na gęstych ekranach rada zabierałaby miejsce treści.
    let place = page == 5 && ui.disk_steps.visible_child_name().as_deref() != Some("how");
    ui.hint_box.set_visible(page == 0 || (page == 5 && !place));
    refresh_next(ui);
    let (mood, text) = MOODS[page];
    say(ui, mood, tr(text));
    // Powitanie i sama instalacja; reszta ekranów bez komentarza.
    show_bubble(ui, page == 0 || page >= 8);
    if page == 5 {
        // Z dalszych stron wraca się od razu do wyboru dysku albo plików.
        match before {
            6 => pages::back_to_files(ui),
            b if b > 5 => disk_step(ui, "where"),
            _ => disk_step(ui, "how"),
        }
    }
    enter(ui);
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

/// Karty nowej strony wchodzą jedna po drugiej (motyw na Calcite; retro zostają skokowe).
fn enter(ui: &Ui) {
    if ui.theme.get() != Theme::Crystal {
        return;
    }
    let Some(mut widget) = ui.stack.visible_child() else { return };
    // Strona siedzi w przewijanym oknie: szukamy jej pudełka.
    while !widget.has_css_class("c-page") {
        match widget.first_child() {
            Some(child) => widget = child,
            None => return,
        }
    }
    let mut next = widget.first_child();
    let mut n = 0;
    while let Some(part) = next {
        next = part.next_sibling();
        if part.is_visible() {
            calcite::motion::fade_in_after(&part, 0.035 * f64::from(n.min(6)));
            n += 1;
        }
    }
}

/// Na stronie pulpitu bez gotowego obrazu nie da się iść dalej i od razu widać dlaczego.
pub fn refresh_next(ui: &Ui) {
    if ui.page.get() == 5 {
        // Dopóki szukamy plików, nie da się ich przypadkiem pominąć.
        let files = ui.disk_steps.visible_child_name().as_deref() == Some("files");
        ui.next.set_sensitive(!(files && ui.files.borrow().scanning()));
        return;
    }
    let blocked = ui.page.get() == 3 && !crate::desktop::PUBLISHED.contains(&ui.cfg.borrow().desktop.as_str());
    ui.next.set_sensitive(!blocked);
    if ui.page.get() == 3 {
        set_error(ui, if blocked { tr(NOT_PUBLISHED) } else { "" });
    }
}

const NOT_PUBLISHED: &str = "Obraz tego pulpitu nie jest jeszcze publikowany. Wybierz CrystalDE, żeby przejść dalej.";

/// Podpisy przycisków i ramka zależą od motywu i strony.
pub fn relabel(ui: &Ui) {
    let page = ui.page.get();
    let retro = matches!(ui.theme.get(), Theme::Win9x | Theme::Xp);
    ui.back.set_label(if retro { tr("< Wstecz") } else { tr("Wstecz") });
    ui.next.set_label(match (page == 7, retro) {
        (true, false) => tr("Zainstaluj"),
        (true, true) => tr("Zainstaluj >"),
        (false, false) => tr("Dalej"),
        (false, true) => tr("Dalej >"),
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
        2 => {
            c::validate_full_name(&cfg.user.full_name)?;
            c::validate_username(&cfg.user.name)?;
            c::validate_password(&cfg.user.password)?;
            if ui.password2.text() != cfg.user.password.as_str() {
                return Err(tr("Hasła nie są takie same.").into());
            }
            c::validate_hostname(&cfg.hostname)
        }
        3 if !crate::desktop::PUBLISHED.contains(&cfg.desktop.as_str()) => Err(tr(NOT_PUBLISHED).into()),
        5 => {
            cfg.validate(&ui.catalog).map_err(|e| {
                if e.starts_with("Niepoprawne urządzenie") { tr("Wybierz dysk lub wszystkie wymagane partycje.").into() } else { e }
            })?;
            let need = estimate(&ui.catalog, &cfg).required_disk_mb(cfg.disk.swap_gb());
            let have = ui.disk_size_mb.get();
            if have < need {
                return Err(trf("Za mało miejsca: potrzeba około {need}, wybrane ma {have}.", &[("need", &size(need)), ("have", &size(have))]));
            }
            Ok(())
        }
        7 if !ui.confirm.is_active() => Err(tr("Zaznacz potwierdzenie pod podsumowaniem.").into()),
        7 => cfg.validate(&ui.catalog),
        _ => Ok(()),
    }
}

/// Przełącza stronę dysku między pytaniem „jak” a wyborem „gdzie”.
pub fn disk_step(ui: &Rc<Ui>, step: &str) {
    ui.disk_steps.set_visible_child_name(step);
    set_error(ui, "");
    ui.hint_box.set_visible(step == "how");
    ui.subtitle.set_label(match (step, ui.advanced.get()) {
        ("how", _) => tr("Jak chcesz zainstalować CrystalOS?"),
        ("files", _) => tr("Zabierz swoje pliki ze starego systemu."),
        (_, false) => tr("Na którym dysku zainstalować?"),
        (_, true) => tr("Przygotuj partycje i wskaż, do czego służą."),
    });
    if step == "files" {
        pages::show_files(ui);
    }
    if let Some(child) = ui.disk_steps.visible_child() {
        calcite::motion::fade_in(&child);
    }
    refresh_next(ui);
}

fn advance(ui: &Rc<Ui>) {
    let page = ui.page.get();
    if page == 5 && ui.disk_steps.visible_child_name().as_deref() == Some("how") {
        disk_step(ui, "where");
        return;
    }
    let files_step = page == 5 && ui.disk_steps.visible_child_name().as_deref() == Some("files");
    if files_step {
        if ui.files.borrow().scanning() {
            return;
        }
        if let Err(e) = pages::apply_files(ui) {
            set_error(ui, &message(&e));
            say(ui, Mood::Error, tr("Ojej, coś tu nie gra."));
            return;
        }
        show(ui, page + 1);
        return;
    }
    if page == 1 && ui.live {
        ui.next.set_sensitive(false);
        let u = ui.clone();
        gtk::glib::spawn_future_local(async move {
            let online = gtk::gio::spawn_blocking(system::online).await.unwrap_or(false);
            u.next.set_sensitive(true);
            // W międzyczasie można było się cofnąć albo nacisnąć „Dalej” drugi raz.
            if u.page.get() != 1 {
                return;
            }
            if online {
                show(&u, 2);
            } else {
                set_error(&u, tr("Brak internetu. Połącz się z siecią, aby pobrać system."));
                say(&u, Mood::Error, tr("Ojej, coś tu nie gra."));
            }
        });
        return;
    }
    if page == 5 {
        // Stary wybór plików mógł dotyczyć innego dysku.
        ui.cfg.borrow_mut().transfer = None;
    }
    if let Err(e) = check_page(ui, page) {
        set_error(ui, &message(&e));
        say(ui, Mood::Error, tr("Ojej, coś tu nie gra."));
        return;
    }
    if page == 5 && ui.files.borrow().worth_asking() {
        disk_step(ui, "files");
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
    bar.append(&ui.delta);
    bar.append(&ui.size);
    bar.append(&ui.next);
    bar
}

#[cfg(test)]
mod tests {
    #[test]
    fn bubble_lines_stay_short() {
        assert_eq!(super::wrapped("Przeczytaj uważnie, zanim zainstalujesz.", 22), "Przeczytaj uważnie,\nzanim zainstalujesz.");
        assert_eq!(super::wrapped("Cześć!\nPomogę.", 22), "Cześć!\nPomogę.");
    }
}
