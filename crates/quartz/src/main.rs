//! Quartz: stan systemu, aktualizacje, naprawa, kopie plików i sprzęt.
//! Wygląd według docs/design/calcite/STYL.md.

mod backup;
mod diagnostics;
mod restore;
mod system;

use calcite::dialog::{AlertDialog, ResponseAppearance};
use calcite::shell::Shell;
use calcite::sidebar::{Item, Lead, Sidebar};
use calcite::ui::{self, Kind};
use crystalos_ui::{Cancel, Event, spawn};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use system::{Class, Status, SystemUpdate};

const HELPER: &str = "/usr/libexec/crystalos/system-action";
const HEALTH: &str = "/usr/lib/greenboot/check/required.d/50-crystalos.sh";
const FAILURE: &str = "/var/lib/crystalos/last-failure";
const FIRSTBOOT: &str = "crystal-firstboot";
const SKEL: &str = "/etc/skel/.config/crystalde";
const BLOCKED: &str = "/var/lib/crystalos/update-blocked";
const BAD: &str = "/var/lib/crystalos/bad-digests";
const AKSEL: &[u8] = include_bytes!("../data/aksel.png");
const CSS: &str = include_str!("style.css");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    State,
    Updates,
    Repair,
    Backups,
    Hardware,
}

const PAGES: [(Page, &str, &str, &str); 5] = [
    (Page::State, "go-home-symbolic", "blue", "Stan"),
    (Page::Updates, "folder-download-symbolic", "green", "Aktualizacje"),
    (Page::Repair, "preferences-system-symbolic", "orange", "Naprawa"),
    (Page::Backups, "document-open-recent-symbolic", "violet", "Kopie plików"),
    (Page::Hardware, "computer-symbolic", "gray", "Sprzęt"),
];

struct Win {
    window: gtk::ApplicationWindow,
    body: gtk::Box,
    sidebar: Sidebar,
    items: Vec<Item>,
    page: Cell<Page>,
    status: RefCell<Status>,
    /// Wynik ostatniego sprawdzenia; `None` przed nim albo gdy się nie udało.
    check: RefCell<Option<system::Check>>,
    /// Czemu nie udało się odczytać systemu.
    error: RefCell<Option<String>>,
    checking: Cell<bool>,
    checked_at: RefCell<String>,
    busy: Cell<bool>,
    /// Numer ostatniego sprawdzania: spóźniona odpowiedź starszego nie nadpisuje nowszej.
    generation: Cell<u32>,
}

fn main() -> glib::ExitCode {
    // Argument pochodzi z akcji wpisu .desktop (wyszukiwarka, dock). Osobna instancja, żeby
    // działał także przy już otwartym oknie.
    let request = std::env::args().nth(1);
    let app = gtk::Application::builder()
        .application_id("dev.crystalos.Quartz")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_startup(|_| {
        if let Some(display) = gdk::Display::default() {
            calcite::theme::apply(&display, &calcite::theme::user_theme());
            let css = gtk::CssProvider::new();
            css.load_from_string(CSS);
            gtk::style_context_add_provider_for_display(
                &display,
                &css,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });
    app.connect_activate(move |app| {
        let win = build(app);
        keep_open_while_busy(&win);
        win.window.present();
        open(&win, Page::State);
        refresh(&win);
        match request.as_deref() {
            Some("update-system") => run(&win, "Aktualizuję system", vec![system_step()]),
            Some("update-apps") => run(&win, "Aktualizuję programy", app_updates()),
            Some("check") => check_health(&win),
            _ => {}
        }
    });
    app.run_with_args::<&str>(&[])
}

fn build(app: &gtk::Application) -> Rc<Win> {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Quartz")
        .default_width(900)
        .default_height(600)
        .build();
    let shell = Shell::new(200);
    let sidebar = Sidebar::new();
    let items: Vec<Item> = PAGES
        .iter()
        .map(|(_, icon, color, name)| sidebar.item(Lead::Tile(icon, color), name))
        .collect();
    shell.sidebar.append(sidebar.widget());
    let version = ui::column(0);
    version.set_valign(gtk::Align::End);
    version.set_vexpand(true);
    version.set_margin_start(8);
    version.set_margin_bottom(4);
    let os = glib::os_info("VERSION_ID").map_or_else(String::new, |v| format!(" {v}"));
    version.append(&ui::label(&format!("CrystalOS{os}"), "cl-name"));
    shell.sidebar.append(&version);
    shell.attach(&window);

    let win = Rc::new(Win {
        window,
        body: shell.body.clone(),
        sidebar,
        items,
        page: Cell::new(Page::State),
        status: Default::default(),
        check: Default::default(),
        error: Default::default(),
        checking: Default::default(),
        checked_at: Default::default(),
        busy: Default::default(),
        generation: Default::default(),
    });
    for (item, (page, ..)) in win.items.iter().zip(PAGES) {
        let w = Rc::downgrade(&win);
        item.button.connect_clicked(move |_| {
            if let Some(w) = w.upgrade().filter(|w| !w.busy.get()) {
                open(&w, page);
            }
        });
    }
    win
}

/// Zamknięcie okna w trakcie pracy przerywa ją dopiero po potwierdzeniu.
fn keep_open_while_busy(win: &Rc<Win>) {
    let w = Rc::downgrade(win);
    win.window.connect_close_request(move |window| {
        let Some(win) = w.upgrade().filter(|w| w.busy.get()) else {
            return glib::Propagation::Proceed;
        };
        confirm(
            &win,
            "Zamknąć w trakcie pracy?",
            "Przerwana aktualizacja może nie dokończyć się poprawnie.",
            "Zamknij",
            {
                let (win, window) = (win.clone(), window.clone());
                move || {
                    win.busy.set(false);
                    window.close();
                }
            },
        );
        glib::Propagation::Stop
    });
}

fn open(win: &Rc<Win>, page: Page) {
    win.page.set(page);
    let index = PAGES.iter().position(|(p, ..)| *p == page).unwrap_or(0);
    win.sidebar.select(win.items.get(index));
    let content = match page {
        Page::State => state_page(win),
        Page::Updates => updates_page(win),
        Page::Repair => repair_page(win),
        Page::Backups => restore::page(win),
        Page::Hardware => hardware_page(win),
    };
    show(win, &content);
}

fn show(win: &Win, content: &gtk::Box) {
    while let Some(child) = win.body.first_child() {
        win.body.remove(&child);
    }
    content.add_css_class("q-page");
    let scroll = gtk::ScrolledWindow::builder()
        .child(content)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    win.body.append(&scroll);
}

/// Tytuł, jedno zdanie pod nim i najwyżej jeden przycisk.
fn head(title: &str, text: &str, action: Option<&gtk::Button>) -> gtk::Box {
    let out = ui::row(12);
    out.set_margin_bottom(6);
    let words = ui::column(2);
    words.set_hexpand(true);
    let heading = ui::label(title, "cl-heading");
    heading.set_wrap(true);
    words.append(&heading);
    let body = ui::label(text, "cl-body");
    body.set_wrap(true);
    words.append(&body);
    out.append(&words);
    if let Some(action) = action {
        out.append(action);
    }
    out
}

fn section(title: &str) -> gtk::Label {
    ui::label(title, "cl-caps")
}

fn info(win: &Win, title: &str, body: &str) {
    let dialog = AlertDialog::builder().heading(title).body(body).build();
    dialog.add_response("ok", "OK");
    dialog.present(Some(&win.window));
}

fn confirm(win: &Win, title: &str, body: &str, yes: &str, then: impl Fn() + 'static) {
    let dialog = AlertDialog::builder().heading(title).body(body).build();
    dialog.add_response("no", "Anuluj");
    dialog.add_response("yes", yes);
    dialog.set_response_appearance("yes", ResponseAppearance::Suggested);
    dialog.connect_response(None, move |_, response| {
        if response == "yes" {
            then();
        }
    });
    dialog.present(Some(&win.window));
}

/// Jedno polecenie na liście kroków.
#[derive(Clone)]
struct Step {
    title: &'static str,
    command: Vec<String>,
}

fn step(title: &'static str, command: &[&str]) -> Step {
    Step {
        title,
        command: command.iter().map(|s| s.to_string()).collect(),
    }
}

fn helper(title: &'static str, verb: &str) -> Step {
    step(title, &["pkexec", HELPER, verb])
}

fn system_step() -> Step {
    helper("System", "upgrade")
}

fn app_updates() -> Vec<Step> {
    vec![
        helper("Programy CrystalOS", "apps-update"),
        step("Programy ze Sklepu", &["flatpak", "update", "--noninteractive"]),
        step("Programy z plików", &["amethyst", "update"]),
    ]
}

/// Ekran pracy: lista kroków, pasek i dziennik. Z niego wychodzi się dopiero po zakończeniu,
/// żeby nic nie przerwać przypadkiem.
fn run(win: &Rc<Win>, title: &'static str, steps: Vec<Step>) {
    if win.busy.replace(true) {
        return;
    }
    let body = ui::column(14);
    let heading = head(title, "Możesz dalej pracować.", None);
    body.append(&heading);
    let bar = gtk::ProgressBar::new();
    body.append(&bar);
    let list = ui::group();
    // co będzie w którym kroku, żeby było widać, na co się czeka
    let about: Vec<String> = steps
        .iter()
        .map(|s| {
            let check = win.check.borrow();
            let names = |apps: &[system::App]| {
                apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
            };
            let text = check.as_ref().map_or_else(String::new, |c| match s.title {
                "Programy CrystalOS" => names(&c.crystal_apps),
                "Programy ze Sklepu" => names(&c.apps),
                "Programy z plików" => names(&c.appimages),
                _ => String::new(),
            });
            if text.is_empty() { "Czeka".to_string() } else { short_line(&text) }
        })
        .collect();
    let rows: Vec<(gtk::Image, gtk::Label)> = steps
        .iter()
        .zip(&about)
        .filter_map(|(s, about)| {
            let mark = gtk::Image::builder()
                .css_classes(["q-mark"])
                .valign(gtk::Align::Center)
                .pixel_size(12)
                .build();
            let row = ui::item(Some(mark.upcast_ref()), s.title, about, None);
            ui::push(&list, &row);
            Some((mark, subtitle(&row)?))
        })
        .collect();
    body.append(&list);
    let log = gtk::TextView::builder()
        .editable(false)
        .monospace(true)
        .wrap_mode(gtk::WrapMode::WordChar)
        .css_classes(["q-log"])
        .build();
    let scroll = gtk::ScrolledWindow::builder()
        .child(&log)
        .min_content_height(160)
        .css_classes(["cl-card"])
        .build();
    let details = gtk::Expander::builder()
        .label("Szczegóły")
        .child(&scroll)
        .build();
    body.append(&details);
    let done = ui::button("Gotowe", Kind::Primary);
    done.set_halign(gtk::Align::End);
    done.set_visible(false);
    body.append(&done);
    show(win, &body);
    let w = win.clone();
    done.connect_clicked(move |_| {
        open(&w, Page::State);
        refresh(&w);
    });

    let win = win.clone();
    glib::spawn_future_local(async move {
        // pasek pulsuje, dopóki polecenie nie poda procentów
        let known = Rc::new(std::cell::Cell::new(false));
        let pulse = {
            let (bar, known) = (bar.clone(), known.clone());
            glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
                if !known.get() {
                    bar.pulse();
                }
                glib::ControlFlow::Continue
            })
        };
        let buffer = log.buffer();
        let total = steps.len() as f64;
        let mut failed = 0;
        let mut skipped_any = false;
        for (index, (step, (mark, sub))) in steps.iter().zip(&rows).enumerate() {
            mark.add_css_class("now");
            sub.set_text("Pracuję…");
            known.set(false);
            let cancel = Cancel::default();
            let rx = spawn(&step.command, None, &cancel);
            let mut skipped = false;
            let mut last = String::new();
            let mut ok = false;
            while let Ok(event) = rx.recv().await {
                match event {
                    Event::Line(line) => {
                        skipped |= line.starts_with("Nie pobrano:");
                        if let Some(part) = percent(&line) {
                            known.set(true);
                            bar.set_fraction((index as f64 + part) / total);
                        }
                        let short = short_line(&line);
                        if !short.is_empty() {
                            sub.set_text(&short);
                            last = short;
                        }
                        let mut end = buffer.end_iter();
                        buffer.insert(&mut end, &format!("{line}\n"));
                    }
                    Event::Exit(success) => {
                        ok = success;
                        break;
                    }
                }
            }
            mark.remove_css_class("now");
            if ok {
                mark.add_css_class("done");
                mark.set_icon_name(Some("object-select-symbolic"));
                sub.set_text("Gotowe");
            } else {
                // błąd jednego źródła nie zatrzymuje pozostałych
                mark.add_css_class("failed");
                failed += 1;
                if skipped {
                    skipped_any = true;
                    sub.set_text("Najnowsza wersja nie działa na tym komputerze, więc ją pominąłem.");
                } else if last.is_empty() {
                    sub.set_text("Nie udało się");
                } else {
                    sub.set_text(&format!("Nie udało się: {last}"));
                }
            }
        }
        pulse.remove();
        bar.set_fraction(1.0);
        if failed > 0 {
            details.set_expanded(true);
        }
        heading.unparent();
        let (title, text) = match failed {
            0 => ("Gotowe", "Wszystko poszło dobrze."),
            _ if skipped_any && failed == 1 => ("Gotowe", "Jedną wersję pominąłem, reszta poszła dobrze."),
            _ => ("Nie wszystko się udało", "Przy kroku z błędem widać powód."),
        };
        body.prepend(&head(title, text, None));
        win.busy.set(false);
        done.set_visible(true);
    });
}

fn aksel() -> gtk::Image {
    let image = gtk::Image::builder().pixel_size(84).build();
    if let Ok(texture) = gdk::Texture::from_bytes(&glib::Bytes::from_static(AKSEL)) {
        image.set_paintable(Some(&texture));
    }
    image
}

/// Czyta stan i sprawdza aktualizacje w tle; okno jest widoczne od razu.
fn refresh(win: &Rc<Win>) {
    let generation = win.generation.get() + 1;
    win.generation.set(generation);
    win.checking.set(true);
    if !win.busy.get() {
        open(win, win.page.get());
    }
    let win = win.clone();
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(|| {
            let status = Status::read();
            let bad = std::fs::read_to_string(BAD).unwrap_or_default();
            let check = status
                .as_ref()
                .ok()
                .and_then(|s| system::check(s.booted(), &bad));
            (status, check)
        })
        .await;
        let Ok((status, check)) = result else { return };
        if win.generation.get() != generation {
            return;
        }
        match status {
            Ok(status) => {
                win.error.replace(None);
                win.status.replace(status);
            }
            Err(e) => {
                win.error.replace(Some(e));
            }
        }
        win.check.replace(check);
        win.checking.set(false);
        win.checked_at.replace(
            glib::DateTime::now_local()
                .and_then(|t| t.format("%H:%M"))
                .map(|t| format!("Sprawdzone o {t}."))
                .unwrap_or_default(),
        );
        let count = pending(&win);
        let badge = (count > 0).then(|| count.to_string());
        win.items[1].set_badge(badge.as_deref());
        if !win.busy.get() {
            open(&win, win.page.get());
        }
    });
}

/// Ile rzeczy czeka na pobranie.
fn pending(win: &Win) -> usize {
    let staged = win.status.borrow().staged().is_some();
    win.check.borrow().as_ref().map_or(0, |c| {
        c.crystal_apps.len()
            + c.apps.len()
            + c.appimages.len()
            + usize::from(c.system == SystemUpdate::Available && !staged)
    })
}

fn update_all(win: &Rc<Win>) {
    let mut steps = app_updates();
    let due = win.check.borrow().as_ref().is_some_and(|c| c.system == SystemUpdate::Available)
        && win.status.borrow().staged().is_none();
    // bez niczego do pobrania to „Zaktualizuj mimo to”, więc system też
    if due || pending(win) == 0 {
        steps.insert(0, system_step());
    }
    run(win, "Aktualizuję", steps);
}

fn reboot(win: &Rc<Win>) {
    let w = win.clone();
    confirm(win, "Uruchomić ponownie?", "Najpierw zapisz swoją pracę.", "Uruchom ponownie", move || {
        run(&w, "Uruchamiam ponownie", vec![step("Restart", &["systemctl", "reboot"])])
    });
}

/// Duży pas z Akselem: czy wszystko gra, a jeśli nie, co zrobić.
fn banner(win: &Rc<Win>) -> gtk::Box {
    let make = |title: &str, text: &str, tone: &str, label: &str, primary: bool, clicked: fn(&Rc<Win>)| {
        let button = ui::button(label, if primary { Kind::Primary } else { Kind::Tonal });
        let w = win.clone();
        button.connect_clicked(move |_| clicked(&w));
        ui::hero(&aksel(), title, text, tone, Some(&button))
    };
    if win.checking.get() {
        let spinner = gtk::Spinner::builder().spinning(true).valign(gtk::Align::Center).build();
        let out = ui::hero(&aksel(), "Sprawdzam…", "To potrwa tylko chwilę.", "", None);
        out.append(&spinner);
        return out;
    }
    let again: fn(&Rc<Win>) = refresh;
    if let Some(e) = win.error.borrow().as_deref() {
        return make("Nie mogę sprawdzić systemu", e, "warn", "Spróbuj ponownie", false, again);
    }
    let staged = win.status.borrow().staged().is_some();
    if Path::new(BLOCKED).exists() && !win.status.borrow().extra_packages().is_empty() {
        return make("Aktualizacja utknęła", "Blokuje ją któryś z doinstalowanych pakietów.", "warn", "Napraw", true, remove_blocking);
    }
    let count = pending(win);
    let check = win.check.borrow();
    let Some(check) = check.as_ref() else {
        return make("Nie mogę sprawdzić aktualizacji", "Sprawdź, czy komputer ma internet.", "warn", "Spróbuj ponownie", false, again);
    };
    if count > 0 {
        return make("Mam dla Ciebie nowości", &format!("Do pobrania: {count}. Możesz dalej pracować."), "", "Zobacz", true, |w| open(w, Page::Updates));
    }
    if staged {
        return make("Prawie gotowe", "Nowa wersja zacznie działać po ponownym uruchomieniu.", "", "Uruchom ponownie", true, reboot);
    }
    let note = if Path::new(FAILURE).exists() {
        "Ostatnia aktualizacja się nie udała, więc wróciłem do poprzedniej wersji.".to_string()
    } else if check.system == SystemUpdate::Skipped {
        "Pomijam wersję, która tu nie działała. Czekam na poprawioną.".to_string()
    } else {
        format!("{} Nie musisz nic robić.", win.checked_at.borrow())
    };
    make("Wszystko gra", &note, "ok", "Sprawdź ponownie", false, again)
}

fn state_mark(text: &str, ok: bool) -> gtk::Widget {
    ui::label(text, if ok { "cl-ok" } else { "cl-dim" }).upcast()
}

/// Wiersz, który prowadzi do innego działu.
fn jump(win: &Rc<Win>, group: &gtk::Box, icon: &str, color: &str, title: &str, text: &str, page: Page) {
    let row = ui::link(Some(ui::tile(icon, color, 30).upcast_ref()), title, text);
    let w = win.clone();
    row.connect_clicked(move |_| open(&w, page));
    ui::push(group, &row);
}

fn state_page(win: &Rc<Win>) -> gtk::Box {
    let body = ui::column(14);
    body.append(&banner(win));

    let group = ui::group();
    let status = win.status.borrow();
    let version = status.booted().map_or_else(|| "Nieznana wersja".to_string(), describe);
    let current = !win.checking.get() && win.check.borrow().is_some() && pending(win) == 0 && status.staged().is_none();
    let tail = current.then(|| state_mark("Aktualny", true));
    let row = ui::item(Some(ui::tile("folder-download-symbolic", "green", 30).upcast_ref()), "System", &version, tail.as_ref());
    if let Some(d) = status.booted() {
        row.set_tooltip_text(Some(d.image()));
    }
    ui::push(&group, &row);
    if let Some(d) = status.staged() {
        let tail = state_mark("Czeka na restart", false);
        ui::push(&group, &ui::item(Some(ui::tile("system-reboot-symbolic", "orange", 30).upcast_ref()), "Nowa wersja", &describe(d), Some(&tail)));
    }
    let snapshots = restore::found();
    let latest = snapshots.first().map_or_else(|| "Jeszcze nie ma".to_string(), |s| format!("Ostatnia: {}", s.date));
    jump(win, &group, "document-open-recent-symbolic", "violet", "Kopia plików", &latest, Page::Backups);
    let broken = broken_devices();
    let text = if broken == 0 { "Sterowniki działają" } else { "Coś nie ma sterownika" };
    jump(win, &group, "computer-symbolic", if broken == 0 { "gray" } else { "orange" }, "Sprzęt", text, Page::Hardware);
    body.append(&group);

    // Ekran pierwszego startu po „Nie przypominaj” nie pokazuje się sam; stąd można do niego wrócić.
    let pending = std::process::Command::new(FIRSTBOOT).arg("--pending").status().is_ok_and(|s| s.success());
    let extra = status.extra_packages();
    let failure = std::fs::read_to_string(FAILURE).ok();
    if pending || !extra.is_empty() || failure.is_some() {
        let more = ui::group();
        if pending {
            let row = ui::link(Some(ui::tile("folder-download-symbolic", "orange", 30).upcast_ref()), "Dokończ instalację", "Nie wszystko z instalatora jest pobrane");
            row.connect_clicked(|_| {
                // Odbiornik można porzucić: wątek i tak doczeka końca procesu.
                drop(spawn(&[FIRSTBOOT.to_string()], None, &Cancel::default()));
            });
            ui::push(&more, &row);
        }
        if !extra.is_empty() {
            ui::push(&more, &ui::item(None, "Doinstalowane pakiety", &extra.join(", "), None));
        }
        if let Some(failure) = failure {
            ui::push(&more, &ui::item(None, "Cofnięta aktualizacja", failure.trim(), None));
        }
        body.append(&more);
    }
    body
}

fn new_version(app: &system::App) -> String {
    if app.version.is_empty() {
        String::new()
    } else {
        format!("Nowa wersja: {}", app.version)
    }
}

/// Ostatni procent w wierszu dziennika (`… 45% …`).
fn percent(line: &str) -> Option<f64> {
    let end = line.rfind('%')?;
    let start = line[..end]
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |i| i + line[i..].chars().next().map_or(1, char::len_utf8));
    line[start..end]
        .parse::<u8>()
        .ok()
        .filter(|p| *p <= 100)
        .map(|p| f64::from(p) / 100.0)
}

/// Wiersz dziennika jako podpis kroku: bez kodów kolorów i nie za długi.
fn short_line(line: &str) -> String {
    let mut out = String::new();
    let mut escape = false;
    for c in line.chars() {
        match c {
            '\u{1b}' => escape = true,
            c if escape => escape = !c.is_ascii_alphabetic(),
            c if !c.is_control() => out.push(c),
            _ => {}
        }
    }
    let out = out.trim();
    if out.chars().count() > 90 {
        format!("{}…", out.chars().take(89).collect::<String>())
    } else {
        out.to_string()
    }
}

/// Podpis wiersza z `ui::item`.
fn subtitle(row: &gtk::Box) -> Option<gtk::Label> {
    row.first_child()?
        .next_sibling()?
        .last_child()?
        .downcast()
        .ok()
}

fn updates_page(win: &Rc<Win>) -> gtk::Box {
    let body = ui::column(10);
    let count = pending(win);
    let staged = win.status.borrow().staged().map(describe);
    let button = |label: &str, kind, clicked: fn(&Rc<Win>)| {
        let b = ui::button(label, kind);
        let w = win.clone();
        b.connect_clicked(move |_| clicked(&w));
        b
    };
    if win.checking.get() {
        body.append(&head("Aktualizacje", "Sprawdzam, co jest nowego…", None));
        body.append(&gtk::Spinner::builder().spinning(true).halign(gtk::Align::Center).margin_top(32).build());
        return body;
    }
    let check = win.check.borrow();
    let Some(check) = check.as_ref() else {
        body.append(&head("Aktualizacje", "Nie mogę sprawdzić. Czy komputer ma internet?", Some(&button("Spróbuj ponownie", Kind::Tonal, refresh))));
        return body;
    };
    if count > 0 {
        body.append(&head("Aktualizacje", &format!("Do pobrania: {count}"), Some(&button("Aktualizuj wszystko", Kind::Primary, update_all))));
    } else if staged.is_some() {
        body.append(&head("Aktualizacje", "Pobrane. Zadziałają po restarcie.", Some(&button("Uruchom ponownie", Kind::Primary, reboot))));
    } else {
        body.append(&head("Aktualizacje", "Masz najnowsze wersje.", Some(&button("Sprawdź ponownie", Kind::Tonal, refresh))));
    }
    if check.system == SystemUpdate::Available && staged.is_none() {
        body.append(&section("System"));
        let group = ui::group();
        ui::push(
            &group,
            &ui::item(
                Some(ui::tile("folder-download-symbolic", "green", 36).upcast_ref()),
                "Nowa wersja CrystalOS",
                "Poprawki bezpieczeństwa, jądro systemu i programy wbudowane",
                None,
            ),
        );
        body.append(&group);
    }
    if !check.crystal_apps.is_empty() {
        body.append(&section("Programy CrystalOS"));
        let group = ui::group();
        for app in &check.crystal_apps {
            let ver = ui::label(&app.size, "cl-dim");
            ui::push(
                &group,
                &ui::item(
                    Some(ui::tile("applications-system-symbolic", "violet", 36).upcast_ref()),
                    &app.name,
                    "Nowa wersja w nakładce",
                    Some(ver.upcast_ref()),
                ),
            );
        }
        body.append(&group);
    }
    if !check.apps.is_empty() {
        body.append(&section("Programy"));
        let group = ui::group();
        for app in &check.apps {
            let size = ui::label(&app.size, "cl-dim");
            ui::push(&group, &ui::item(Some(ui::tile("view-grid-symbolic", "blue", 36).upcast_ref()), &app.name, &new_version(app), Some(size.upcast_ref())));
        }
        body.append(&group);
    }
    if !check.appimages.is_empty() {
        body.append(&section("Programy z plików (AppImage)"));
        let group = ui::group();
        for app in &check.appimages {
            let size = ui::label(&app.size, "cl-dim");
            ui::push(&group, &ui::item(Some(ui::tile("package-x-generic-symbolic", "orange", 36).upcast_ref()), &app.name, &new_version(app), Some(size.upcast_ref())));
        }
        body.append(&group);
    }
    let note = ui::label("Coś pójdzie nie tak? Zawsze wrócisz do poprzedniej wersji. Aktualizacje pobierają się w tle, a Twoje pliki zostają nietknięte.", "cl-dim");
    note.set_wrap(true);
    note.set_margin_top(6);
    body.append(&note);
    let links = ui::row(8);
    let back = button("Wróć do poprzedniej wersji", Kind::Tonal, rollback);
    back.add_css_class("small");
    links.append(&back);
    if count == 0 {
        let force = button("Zaktualizuj mimo to", Kind::Ghost, update_all);
        force.add_css_class("small");
        links.append(&force);
    }
    body.append(&links);
    body
}

/// Ikona, kolor, tytuł, podpis i działanie karty naprawy.
type Card = (&'static str, &'static str, &'static str, &'static str, fn(&Rc<Win>));

fn repair_page(win: &Rc<Win>) -> gtk::Box {
    let body = ui::column(14);
    body.append(&head("Co nie działa?", "Wybierz, a ja sprawdzę. Zanim coś zmienię, zapytam.", None));
    let grid = gtk::Grid::builder().column_spacing(12).row_spacing(12).column_homogeneous(true).build();
    let cards: [Card; 6] = [
        ("edit-undo-symbolic", "blue", "Zepsuło się po aktualizacji", "Wróć do poprzedniej wersji", rollback),
        ("network-wireless-symbolic", "green", "Wi-Fi albo obraz", "Sprawdzę sterowniki", |w| open(w, Page::Hardware)),
        ("video-display-symbolic", "violet", "Pulpit wygląda dziwnie", "Przywróć domyślny, z kopią", reset_desktop),
        ("text-x-generic-symbolic", "gray", "Zniknął plik", "Odzyskaj z kopii", |w| open(w, Page::Backups)),
        ("emblem-system-symbolic", "orange", "Coś innego (diagnostyka)", "Internet, dysk, dźwięk i usługi", run_diagnostics),
        ("document-save-symbolic", "blue", "Raport do pomocy", "Zapisz bez hasła i loginu", save_report),
    ];
    for (i, (icon, color, title, text, clicked)) in cards.into_iter().enumerate() {
        let inner = ui::column(6);
        let tile = ui::tile(icon, color, 40);
        tile.set_halign(gtk::Align::Start);
        inner.append(&tile);
        let name = ui::label(title, "cl-name");
        name.set_wrap(true);
        name.set_margin_top(10);
        inner.append(&name);
        let sub = ui::label(text, "cl-dim");
        sub.set_wrap(true);
        inner.append(&sub);
        let card = gtk::Button::builder().child(&inner).css_classes(["cl-card", "q-choice"]).build();
        let w = win.clone();
        card.connect_clicked(move |_| clicked(&w));
        grid.attach(&card, (i % 3) as i32, (i / 3) as i32, 1, 1);
    }
    body.append(&grid);
    body
}

fn rollback(win: &Rc<Win>) {
    let previous = win.status.borrow().previous().map(describe);
    let Some(previous) = previous else {
        return info(win, "Nie ma do czego wracać", "Na tym komputerze nie ma wcześniejszej wersji systemu.");
    };
    let w = win.clone();
    confirm(
        win,
        "Wrócić do poprzedniej wersji?",
        &format!("System wróci do wersji {previous} po ponownym uruchomieniu. Twoje pliki zostają."),
        "Wróć",
        move || run(&w, "Przywracam poprzednią wersję", vec![helper("Poprzednia wersja", "rollback")]),
    );
}

fn reset_desktop(win: &Rc<Win>) {
    let w = win.clone();
    confirm(
        win,
        "Przywrócić domyślny pulpit?",
        "Panel, skróty i tapety wrócą do ustawień początkowych po ponownym zalogowaniu. Obecne zapiszę w kopii.",
        "Przywróć",
        move || {
            let stamp = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
            match system::reset_desktop(&glib::user_config_dir(), Path::new(SKEL), stamp) {
                Ok(Some(backup)) => info(&w, "Przywrócono", &format!("Wyloguj się, żeby zobaczyć zmiany. Kopia: {}", backup.display())),
                Ok(None) => info(&w, "Nic do zrobienia", "Pulpit ma już ustawienia domyślne."),
                Err(e) => info(&w, "Nie udało się", &e.to_string()),
            }
        },
    );
}

fn remove_blocking(win: &Rc<Win>) {
    let list = win.status.borrow().extra_packages().join(", ");
    let w = win.clone();
    confirm(
        win,
        "Usunąć doinstalowane pakiety?",
        &format!("Znikną: {list}. Twoje pliki zostają, a pakiety możesz potem zainstalować ponownie."),
        "Usuń i zaktualizuj",
        move || run(&w, "Aktualizuję system", vec![helper("System", "upgrade-clean")]),
    );
}

fn check_health(win: &Rc<Win>) {
    run(win, "Sprawdzam system", vec![step("Biblioteki, pulpit i ekran logowania", &[HEALTH])]);
}

fn run_diagnostics(win: &Rc<Win>) {
    let win = win.clone();
    glib::spawn_future_local(async move {
        let checks = gio::spawn_blocking(diagnostics::run_checks)
            .await
            .unwrap_or_default();
        let body = ui::column(14);
        let back = ui::button("Wróć do naprawy", Kind::Tonal);
        let w = win.clone();
        back.connect_clicked(move |_| open(&w, Page::Repair));
        body.append(&head(
            "Wyniki diagnostyki",
            "Szybkie sprawdzenie internetu, miejsca na dysku, dźwięku, sterowników i usług.",
            Some(&back),
        ));
        let group = ui::group();
        for item in checks {
            let (icon, color, tag, ok) = match item.level {
                diagnostics::Level::Ok => ("object-select-symbolic", "green", "OK", true),
                diagnostics::Level::Warn => ("dialog-warning-symbolic", "orange", "Uwaga", false),
                diagnostics::Level::Error => ("dialog-error-symbolic", "orange", "Problem", false),
            };
            let tail = state_mark(tag, ok);
            ui::push(
                &group,
                &ui::item(
                    Some(ui::tile(icon, color, 32).upcast_ref()),
                    item.title,
                    &item.detail,
                    Some(&tail),
                ),
            );
        }
        body.append(&group);
        let actions = ui::row(8);
        let health = ui::button("Głębokie sprawdzanie systemu", Kind::Tonal);
        let w1 = win.clone();
        health.connect_clicked(move |_| check_health(&w1));
        actions.append(&health);
        let report = ui::button("Zapisz raport do pomocy", Kind::Primary);
        let w2 = win.clone();
        report.connect_clicked(move |_| save_report(&w2));
        actions.append(&report);
        body.append(&actions);
        show(&win, &body);
    });
}

fn save_report(win: &Rc<Win>) {
    let win = win.clone();
    let stamp = glib::DateTime::now_local()
        .and_then(|t| t.format("%Y-%m-%d_%H%M"))
        .map_or_else(|_| "raport".into(), |s| s.to_string());
    let home = glib::home_dir();
    let dest = if home.join("Pulpit").is_dir() {
        home.join("Pulpit")
    } else if home.join("Desktop").is_dir() {
        home.join("Desktop")
    } else {
        home
    };
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(move || diagnostics::generate_report(&dest, &stamp))
            .await
            .unwrap_or_else(|_| Err("Generowanie raportu zostało przerwane.".into()));
        match result {
            Ok(path) => {
                let dialog = AlertDialog::builder()
                    .heading("Raport zapisany")
                    .body(format!(
                        "Plik znajduje się tutaj:\n{}\n\nNie zawiera Twojego hasła ani nazwy użytkownika.",
                        path.display()
                    ))
                    .build();
                dialog.add_response("ok", "OK");
                dialog.add_response("open", "Otwórz folder");
                dialog.set_response_appearance("open", ResponseAppearance::Suggested);
                let window = win.window.clone();
                let parent = path.parent().map(Path::to_path_buf);
                dialog.connect_response(None, move |_, response| {
                    if response == "open"
                        && let Some(dir) = &parent
                    {
                        let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(dir)));
                        launcher.launch(Some(&window), gio::Cancellable::NONE, |_| {});
                    }
                });
                dialog.present(Some(&win.window));
            }
            Err(e) => info(&win, "Nie udało się zapisać raportu", &e),
        }
    });
}

fn cleanup_disk(win: &Rc<Win>) {
    let w = win.clone();
    confirm(
        win,
        "Uporządkować miejsce na dysku?",
        "Usunę nieużywane składniki Flatpaków i zbędne obrazy kontenerów. Twoje pliki i zainstalowane programy zostaną.",
        "Uporządkuj",
        move || {
            run(
                &w,
                "Porządkuję dysk",
                vec![
                    step("Nieużywane składniki Flatpak", &["flatpak", "uninstall", "--unused", "--noninteractive"]),
                    step("Stare obrazy kontenerów", &["podman", "image", "prune", "-f"]),
                ],
            );
        },
    );
}

/// Najpierw tylko sprawdzenie; instalacja sterowników sprzętu wymaga osobnej zgody.
fn check_firmware(win: &Rc<Win>) {
    let win = win.clone();
    glib::spawn_future_local(async move {
        let code = gio::spawn_blocking(|| {
            let quiet = |args: &[&str]| {
                std::process::Command::new("fwupdmgr")
                    .args(args)
                    .stdin(std::process::Stdio::null())
                    .output()
                    .ok()
                    .and_then(|o| o.status.code())
            };
            quiet(&["refresh"]);
            quiet(&["get-updates"])
        })
        .await
        .ok()
        .flatten();
        match code {
            Some(0) => {
                let w = win.clone();
                confirm(
                    &win,
                    "Zainstalować aktualizacje sprzętu?",
                    "Podłącz zasilacz i nie wyłączaj komputera w trakcie. Część zmian zadziała po restarcie.",
                    "Zainstaluj",
                    move || {
                        run(&w, "Aktualizuję sprzęt", vec![step("Oprogramowanie urządzeń", &["fwupdmgr", "update", "--assume-yes", "--no-reboot-check"])]);
                    },
                );
            }
            // 2 to dla fwupdmgr „nie ma nic do zrobienia”
            Some(2) => info(&win, "Sprzęt jest aktualny", "Producenci nie mają nic nowego."),
            _ => info(&win, "Nie udało się sprawdzić", "Ten komputer może nie obsługiwać takich aktualizacji."),
        }
    });
}

fn broken_devices() -> usize {
    system::devices(Path::new("/sys/bus/pci/devices"))
        .iter()
        .filter(|d| d.driver.is_none())
        .count()
}

fn hardware_page(win: &Rc<Win>) -> gtk::Box {
    let body = ui::column(14);
    let text = if broken_devices() == 0 { "Wszystkie urządzenia mają sterowniki." } else { "Któreś urządzenie nie ma sterownika." };
    body.append(&head("Sprzęt", text, None));
    let group = ui::group();
    for d in system::devices(Path::new("/sys/bus/pci/devices")) {
        let (kind, icon) = match d.class {
            Class::Graphics => ("Karta graficzna", "video-display-symbolic"),
            Class::Network => ("Karta sieciowa", "network-wireless-symbolic"),
        };
        let advice = d.advice();
        let tail = advice.is_none().then(|| state_mark("Działa", true));
        let row = ui::item(
            Some(ui::tile(icon, if advice.is_some() { "orange" } else { "green" }, 36).upcast_ref()),
            &format!("{kind} {}", d.vendor_name()),
            advice.unwrap_or(""),
            tail.as_ref(),
        );
        row.set_tooltip_text(Some(&format!("{:04x}:{:04x}, sterownik: {}", d.vendor, d.product, d.driver.as_deref().unwrap_or("brak"))));
        ui::push(&group, &row);
    }
    let firmware = ui::link(Some(ui::tile("computer-symbolic", "gray", 36).upcast_ref()), "Aktualizacje od producenta", "BIOS i urządzenia");
    let w = win.clone();
    firmware.connect_clicked(move |_| check_firmware(&w));
    ui::push(&group, &firmware);
    body.append(&group);

    let data_path = if Path::new("/var").is_dir() { Path::new("/var") } else { Path::new("/") };
    if let Some(du) = diagnostics::disk_usage(data_path) {
        body.append(&section("Dysk z danymi"));
        let disk_group = ui::group();
        let clean = ui::button("Uporządkuj", Kind::Tonal);
        clean.add_css_class("small");
        let w = win.clone();
        clean.connect_clicked(move |_| cleanup_disk(&w));
        let sub = format!("Wolne: {} z {} (zajęte {}%)", du.human_avail(), du.human_total(), du.used_percent());
        let color = if du.used_percent() >= 90 { "orange" } else { "blue" };
        ui::push(
            &disk_group,
            &ui::item(
                Some(ui::tile("drive-harddisk-symbolic", color, 36).upcast_ref()),
                "Miejsce na programy i pliki",
                &sub,
                Some(clean.upcast_ref()),
            ),
        );
        body.append(&disk_group);
    }
    body
}

fn describe(d: &system::Deployment) -> String {
    let date = glib::DateTime::from_unix_local(d.timestamp as i64)
        .ok()
        .filter(|_| d.timestamp > 0)
        .and_then(|t| t.format("%d.%m.%Y").ok());
    match date {
        Some(date) => format!("{} z {date}", d.version),
        None => d.version.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_is_read_from_a_line() {
        assert_eq!(percent("Pobieranie ▕███ ▏ 45% 2 MB/s"), Some(0.45));
        assert_eq!(percent("100%"), Some(1.0));
        assert_eq!(percent("bez procentów"), None);
        assert_eq!(short_line("\u{1b}[1;32m✓\u{1b}[0m gotowe\r"), "✓ gotowe");
    }
}
