//! Quartz: jeden ekran mówi, czy wszystko gra. Reszta jest o krok dalej.

mod restore;
mod system;

use adw::prelude::*;
use crystalos_ui::{Cancel, Event, TaskView, spawn, theme};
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

const CSS: &str = "
.q-hero { border-radius: 14px; border: 1px solid alpha(currentColor, 0.08); padding: 22px 16px;
  background: radial-gradient(circle at 50% 30%, rgba(242, 87, 207, 0.22), transparent 55%); }
.q-title { font-size: 24px; font-weight: 800; }
.q-badge { min-width: 40px; min-height: 40px; border-radius: 99px; color: #ffffff; background: @accent_bg_color; }
.q-badge.ok { background: #2ea86a; }
.q-badge.warn { background: #c9701c; }
.q-main { min-width: 180px; }
";

struct Win {
    window: adw::ApplicationWindow,
    nav: adw::NavigationView,
    /// Miejsce na stan systemu na ekranie głównym.
    hero: gtk::Box,
    status: RefCell<Status>,
    busy: Cell<bool>,
    /// Numer ostatniego sprawdzania: spóźniona odpowiedź starszego nie nadpisuje nowszej.
    generation: Cell<u32>,
}

fn main() -> glib::ExitCode {
    // Argument pochodzi z akcji wpisu .desktop (wyszukiwarka, dock). Osobna instancja, żeby
    // działał także przy już otwartym oknie.
    let request = std::env::args().nth(1);
    let app = adw::Application::builder()
        .application_id("dev.crystalos.Quartz")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_startup(|_| {
        theme::install(false);
        if let Some(display) = gdk::Display::default() {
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
        let nav = adw::NavigationView::new();
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Quartz")
            .default_width(460)
            .default_height(640)
            .width_request(360)
            .height_request(360)
            .content(&nav)
            .build();
        let win = Rc::new(Win {
            window,
            nav,
            hero: gtk::Box::new(gtk::Orientation::Vertical, 0),
            status: Default::default(),
            busy: Default::default(),
            generation: Default::default(),
        });
        win.nav.add(&home(&win));
        keep_open_while_busy(&win);
        win.window.present();
        refresh(&win);
        match request.as_deref() {
            Some("update-system") => run(&win, "Aktualizuję system", vec![helper("upgrade")]),
            Some("update-apps") => run(&win, "Aktualizuję programy", app_updates()),
            Some("check") => check_health(&win),
            _ => {}
        }
    });
    app.run_with_args::<&str>(&[])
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
            "Zamknij mimo to",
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

fn page(title: &str, content: &impl IsA<gtk::Widget>) -> adw::NavigationPage {
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    let clamp = adw::Clamp::builder()
        .maximum_size(520)
        .child(content)
        .margin_top(6)
        .margin_bottom(18)
        .margin_start(14)
        .margin_end(14)
        .build();
    view.set_content(Some(
        &gtk::ScrolledWindow::builder()
            .child(&clamp)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build(),
    ));
    adw::NavigationPage::builder()
        .title(title)
        .child(&view)
        .build()
}

fn column() -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, 14)
}

fn row(group: &adw::PreferencesGroup, icon: &str, title: &str, subtitle: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(theme::escape(title))
        .subtitle(theme::escape(subtitle))
        .build();
    if !icon.is_empty() {
        row.add_prefix(&gtk::Image::from_icon_name(icon));
    }
    group.add(&row);
    row
}

/// Przycisk na końcu wiersza.
fn button(row: &adw::ActionRow, label: &str, class: Option<&str>) -> gtk::Button {
    let button = gtk::Button::builder()
        .label(label)
        .valign(gtk::Align::Center)
        .build();
    if let Some(class) = class {
        button.add_css_class(class);
    }
    row.add_suffix(&button);
    button
}

/// Wiersz, który coś otwiera po kliknięciu.
fn link(
    group: &adw::PreferencesGroup,
    icon: &str,
    title: &str,
    subtitle: &str,
    open: impl Fn() + 'static,
) {
    let row = row(group, icon, title, subtitle);
    row.set_activatable(true);
    row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    row.connect_activated(move |_| open());
}

fn info(win: &Win, title: &str, body: &str) {
    let dialog = adw::AlertDialog::new(Some(title), Some(body));
    dialog.add_response("ok", "OK");
    dialog.present(Some(&win.window));
}

fn confirm(win: &Win, title: &str, body: &str, yes: &str, then: impl Fn() + 'static) {
    let dialog = adw::AlertDialog::new(Some(title), Some(body));
    dialog.add_responses(&[("no", "Anuluj"), ("yes", yes)]);
    dialog.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
    dialog.connect_response(Some("yes"), move |_, _| then());
    dialog.present(Some(&win.window));
}

fn helper(verb: &str) -> Vec<String> {
    argv(&["pkexec", HELPER, verb])
}

fn argv(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn app_updates() -> Vec<Vec<String>> {
    vec![
        helper("apps-update"),
        argv(&["flatpak", "update", "--noninteractive"]),
        argv(&["amethyst", "update"]),
    ]
}

/// Strona postępu. Cofnąć się można dopiero po zakończeniu, żeby nic nie przerwać przypadkiem.
fn run(win: &Rc<Win>, title: &'static str, commands: Vec<Vec<String>>) {
    if win.busy.replace(true) {
        return;
    }
    let progress = TaskView::new();
    progress.root.set_vexpand(true);
    let done = gtk::Button::builder()
        .label("Gotowe")
        .halign(gtk::Align::Center)
        .css_classes(["pill", "suggested-action"])
        .visible(false)
        .build();
    progress.root.append(&done);
    let shown = page(title, &progress.root);
    shown.set_can_pop(false);
    win.nav.push(&shown);
    let nav = win.nav.clone();
    done.connect_clicked(move |_| {
        nav.pop_to_tag("home");
    });
    let w = win.clone();
    shown.connect_hidden(move |_| refresh(&w));
    let win = win.clone();
    glib::spawn_future_local(async move {
        let mut failed = None;
        let steps = commands.len() as f64;
        for (i, command) in commands.iter().enumerate() {
            progress.set_step(&format!("{title}…"), i as f64 / steps);
            let cancel = Cancel::default();
            let rx = spawn(command, None, &cancel);
            let mut skipped = false;
            while let Ok(event) = rx.recv().await {
                match event {
                    Event::Line(line) => {
                        skipped |= line.starts_with("Nie pobrano:");
                        progress.log(&line);
                    }
                    Event::Exit(true) => break,
                    Event::Exit(false) => {
                        failed = Some(if skipped {
                            "Najnowsza wersja nie działa na tym komputerze, więc ją pominąłem."
                        } else {
                            "Nie udało się. Zajrzyj do szczegółów poniżej."
                        });
                        break;
                    }
                }
            }
        }
        progress.set_step(failed.unwrap_or("Gotowe!"), 1.0);
        if failed.is_some() {
            progress.show_log();
        }
        win.busy.set(false);
        shown.set_can_pop(true);
        done.set_visible(true);
    });
}

fn hero(win: &Win, badge: &str, class: &str, title: &str, subtitle: &str) -> gtk::Box {
    while let Some(child) = win.hero.first_child() {
        win.hero.remove(&child);
    }
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .css_classes(["q-hero"])
        .build();
    let overlay = gtk::Overlay::builder().halign(gtk::Align::Center).build();
    let aksel = gtk::Image::builder().pixel_size(150).build();
    if let Ok(texture) = gdk::Texture::from_bytes(&glib::Bytes::from_static(AKSEL)) {
        aksel.set_paintable(Some(&texture));
    }
    overlay.set_child(Some(&aksel));
    let mark: gtk::Widget = if badge.is_empty() {
        adw::Spinner::new().upcast()
    } else {
        gtk::Image::from_icon_name(badge).upcast()
    };
    mark.add_css_class("q-badge");
    if !class.is_empty() {
        mark.add_css_class(class);
    }
    mark.set_halign(gtk::Align::End);
    mark.set_valign(gtk::Align::End);
    overlay.add_overlay(&mark);
    b.append(&overlay);
    for (text, class) in [(title, "q-title"), (subtitle, "dim-label")] {
        b.append(
            &gtk::Label::builder()
                .label(text)
                .wrap(true)
                .justify(gtk::Justification::Center)
                .css_classes([class])
                .build(),
        );
    }
    win.hero.append(&b);
    b
}

fn main_button(parent: &gtk::Box, label: &str, primary: bool, clicked: impl Fn() + 'static) {
    let button = gtk::Button::builder()
        .label(label)
        .halign(gtk::Align::Center)
        .margin_top(8)
        .css_classes(["pill", "q-main"])
        .build();
    if primary {
        button.add_css_class("suggested-action");
    }
    button.connect_clicked(move |_| clicked());
    parent.append(&button);
}

/// Czyta stan i sprawdza aktualizacje w tle; okno jest widoczne od razu.
fn refresh(win: &Rc<Win>) {
    let generation = win.generation.get() + 1;
    win.generation.set(generation);
    hero(win, "", "", "Sprawdzam…", "To potrwa tylko chwilę.");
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
        show_state(&win, status, check);
    });
}

fn show_state(win: &Rc<Win>, status: Result<Status, String>, check: Option<system::Check>) {
    let again = {
        let w = win.clone();
        move || refresh(&w)
    };
    let status = match status {
        Ok(status) => status,
        Err(e) => {
            let b = hero(
                win,
                "dialog-warning-symbolic",
                "warn",
                "Nie mogę sprawdzić systemu",
                &e,
            );
            return main_button(&b, "Spróbuj ponownie", false, again);
        }
    };
    let staged = status.staged().is_some();
    let blocked = Path::new(BLOCKED).exists() && !status.extra_packages().is_empty();
    *win.status.borrow_mut() = status;
    let w = win.clone();

    if blocked {
        let b = hero(
            win,
            "dialog-warning-symbolic",
            "warn",
            "Aktualizacja utknęła",
            "Blokuje ją któryś z doinstalowanych pakietów.",
        );
        return main_button(&b, "Napraw", true, move || remove_blocking(&w));
    }
    let Some(check) = check else {
        let b = hero(
            win,
            "dialog-warning-symbolic",
            "warn",
            "Nie mogę sprawdzić aktualizacji",
            "Sprawdź, czy komputer ma internet.",
        );
        return main_button(&b, "Spróbuj ponownie", false, again);
    };
    // Pobrana już wersja nie jest „do pobrania”, czeka tylko na restart.
    let system = check.system == SystemUpdate::Available && !staged;
    if system || check.apps > 0 {
        let what = match (system, check.apps) {
            (true, 0) => "Nowa wersja systemu.".to_string(),
            (true, n) => format!("System i programy: {n}."),
            (false, n) => format!("Programy do zaktualizowania: {n}."),
        };
        let b = hero(
            win,
            "folder-download-symbolic",
            "",
            "Mam dla Ciebie nowości",
            &format!("{what} Możesz dalej pracować."),
        );
        return main_button(&b, "Aktualizuj wszystko", true, move || {
            let mut commands = app_updates();
            if system {
                commands.insert(0, helper("upgrade"));
            }
            run(&w, "Aktualizuję", commands);
        });
    }
    if staged {
        let b = hero(
            win,
            "system-reboot-symbolic",
            "",
            "Prawie gotowe",
            "Nowa wersja zacznie działać po ponownym uruchomieniu.",
        );
        return main_button(&b, "Uruchom ponownie", true, move || {
            confirm(
                &w,
                "Uruchomić ponownie?",
                "Najpierw zapisz swoją pracę.",
                "Uruchom ponownie",
                {
                    let w = w.clone();
                    move || {
                        run(
                            &w,
                            "Uruchamiam ponownie",
                            vec![argv(&["systemctl", "reboot"])],
                        )
                    }
                },
            );
        });
    }
    let time = glib::DateTime::now_local()
        .and_then(|t| t.format("%H:%M"))
        .map(|t| format!("Sprawdzone o {t}."))
        .unwrap_or_default();
    let note = if Path::new(FAILURE).exists() {
        "Ostatnia aktualizacja się nie udała, więc wróciłem do poprzedniej wersji.".to_string()
    } else if check.system == SystemUpdate::Skipped {
        "Pomijam wersję, która tu nie działała. Czekam na poprawioną.".to_string()
    } else {
        time
    };
    let b = hero(win, "object-select-symbolic", "ok", "Wszystko gra!", &note);
    main_button(&b, "Sprawdź ponownie", false, again);
}

fn home(win: &Rc<Win>) -> adw::NavigationPage {
    let body = column();
    body.append(&win.hero);
    let broken: Vec<_> = system::devices(Path::new("/sys/bus/pci/devices"))
        .into_iter()
        .filter(|d| d.driver.is_none())
        .collect();
    let group = adw::PreferencesGroup::new();
    let w = win.clone();
    if !broken.is_empty() {
        link(
            &group,
            "dialog-warning-symbolic",
            "Coś w komputerze nie działa",
            "Brakuje sterownika",
            move || {
                w.nav.push(&hardware_page(&w));
            },
        );
    }
    // Ekran pierwszego startu po „Nie przypominaj” nie pokazuje się sam; stąd można do niego wrócić.
    let pending = std::process::Command::new(FIRSTBOOT)
        .arg("--pending")
        .status()
        .is_ok_and(|s| s.success());
    if pending {
        link(
            &group,
            "folder-download-symbolic",
            "Dokończ instalację",
            "Nie wszystko z instalatora jest pobrane",
            || {
                // Odbiornik można porzucić: wątek i tak doczeka końca procesu.
                drop(spawn(&argv(&[FIRSTBOOT]), None, &Cancel::default()));
            },
        );
    }
    let w = win.clone();
    link(
        &group,
        "help-browser-symbolic",
        "Coś nie działa?",
        "Pomogę to naprawić",
        move || {
            w.nav.push(&help_page(&w));
        },
    );
    let w = win.clone();
    link(
        &group,
        "preferences-system-symbolic",
        "Zaawansowane",
        "Wersje, sterowniki, naprawy",
        move || {
            w.nav.push(&advanced_page(&w));
        },
    );
    body.append(&group);
    let page = page("Quartz", &body);
    page.set_tag(Some("home"));
    page
}

fn rollback(win: &Rc<Win>) {
    let previous = win.status.borrow().previous().map(describe);
    let Some(previous) = previous else {
        return info(
            win,
            "Nie ma do czego wracać",
            "Na tym komputerze nie ma wcześniejszej wersji systemu.",
        );
    };
    let w = win.clone();
    confirm(
        win,
        "Wrócić do poprzedniej wersji?",
        &format!(
            "System wróci do wersji {previous} po ponownym uruchomieniu. Twoje pliki zostają."
        ),
        "Wróć",
        move || run(&w, "Przywracam poprzednią wersję", vec![helper("rollback")]),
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
                Ok(Some(backup)) => info(
                    &w,
                    "Przywrócono",
                    &format!(
                        "Wyloguj się, żeby zobaczyć zmiany. Kopia: {}",
                        backup.display()
                    ),
                ),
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
        &format!(
            "Znikną: {list}. Twoje pliki zostają, a pakiety możesz potem zainstalować ponownie."
        ),
        "Usuń i zaktualizuj",
        move || run(&w, "Aktualizuję system", vec![helper("upgrade-clean")]),
    );
}

fn check_health(win: &Rc<Win>) {
    run(win, "Sprawdzam system", vec![argv(&[HEALTH])]);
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
                        run(
                            &w,
                            "Aktualizuję sprzęt",
                            vec![argv(&[
                                "fwupdmgr",
                                "update",
                                "--assume-yes",
                                "--no-reboot-check",
                            ])],
                        );
                    },
                );
            }
            // 2 to dla fwupdmgr „nie ma nic do zrobienia”
            Some(2) => info(
                &win,
                "Sprzęt jest aktualny",
                "Producenci nie mają nic nowego.",
            ),
            _ => info(
                &win,
                "Nie udało się sprawdzić",
                "Ten komputer może nie obsługiwać takich aktualizacji.",
            ),
        }
    });
}

fn help_page(win: &Rc<Win>) -> adw::NavigationPage {
    let body = column();
    let group = adw::PreferencesGroup::builder()
        .title("Co się dzieje?")
        .build();
    let w = win.clone();
    link(
        &group,
        "edit-undo-symbolic",
        "Po aktualizacji coś się zepsuło",
        "Wróć do poprzedniej wersji",
        move || rollback(&w),
    );
    let w = win.clone();
    link(
        &group,
        "network-wireless-symbolic",
        "Nie działa Wi-Fi albo obraz",
        "Sprawdzę sterowniki",
        move || {
            w.nav.push(&hardware_page(&w));
        },
    );
    let w = win.clone();
    link(
        &group,
        "preferences-desktop-wallpaper-symbolic",
        "Pulpit wygląda dziwnie",
        "Przywróć domyślny, z kopią",
        move || reset_desktop(&w),
    );
    let w = win.clone();
    link(
        &group,
        "document-revert-symbolic",
        "Zniknął albo zepsuł się plik",
        "Przywróć z codziennej kopii",
        move || restore::open(&w),
    );
    let w = win.clone();
    link(
        &group,
        "help-browser-symbolic",
        "Coś innego",
        "Sprawdzę cały system",
        move || check_health(&w),
    );
    body.append(&group);
    body.append(
        &gtk::Label::builder()
            .label("Zanim cokolwiek zmienię, zapytam. Twoje pliki zostają.")
            .wrap(true)
            .css_classes(["dim-label"])
            .build(),
    );
    page("Pomoc", &body)
}

fn hardware_page(win: &Rc<Win>) -> adw::NavigationPage {
    let body = column();
    let group = adw::PreferencesGroup::builder()
        .title("Twój sprzęt")
        .build();
    for d in system::devices(Path::new("/sys/bus/pci/devices")) {
        let kind = match d.class {
            Class::Graphics => "Karta graficzna",
            Class::Network => "Karta sieciowa",
        };
        let advice = d.advice();
        let text = advice.map_or_else(|| "Działa".to_string(), str::to_string);
        let icon = if advice.is_some() {
            "dialog-warning-symbolic"
        } else {
            "object-select-symbolic"
        };
        let r = row(&group, icon, &format!("{kind} {}", d.vendor_name()), &text);
        r.set_tooltip_text(Some(&format!(
            "{:04x}:{:04x}, sterownik: {}",
            d.vendor,
            d.product,
            d.driver.as_deref().unwrap_or("brak")
        )));
    }
    let w = win.clone();
    link(
        &group,
        "software-update-available-symbolic",
        "Aktualizacje od producenta",
        "BIOS i urządzenia",
        move || check_firmware(&w),
    );
    body.append(&group);
    page("Sprzęt", &body)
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

fn advanced_page(win: &Rc<Win>) -> adw::NavigationPage {
    let body = column();
    let system_group = adw::PreferencesGroup::builder().title("System").build();
    {
        let status = win.status.borrow();
        if let Some(d) = status.booted() {
            // Adres obrazu jest dla obsługi technicznej, nie do czytania: zostaje w podpowiedzi.
            row(&system_group, "", "Zainstalowana wersja", &describe(d))
                .set_tooltip_text(Some(d.image()));
        }
        if let Some(d) = status.staged() {
            row(&system_group, "", "Czeka na restart", &describe(d));
        }
        let extra = status.extra_packages();
        if !extra.is_empty() {
            row(
                &system_group,
                "",
                "Doinstalowane pakiety",
                &extra.join(", "),
            );
        }
    }
    if let Ok(failure) = std::fs::read_to_string(FAILURE) {
        row(
            &system_group,
            "dialog-warning-symbolic",
            "Cofnięta aktualizacja",
            failure.trim(),
        );
    }
    body.append(&system_group);

    let actions = adw::PreferencesGroup::builder().title("Działania").build();
    let w = win.clone();
    link(
        &actions,
        "software-update-available-symbolic",
        "Zaktualizuj wszystko teraz",
        "System i programy",
        move || {
            let mut commands = app_updates();
            commands.insert(0, helper("upgrade"));
            run(&w, "Aktualizuję", commands);
        },
    );
    let w = win.clone();
    link(
        &actions,
        "edit-undo-symbolic",
        "Wróć do poprzedniej wersji",
        "Zadziała po restarcie",
        move || rollback(&w),
    );
    let w = win.clone();
    link(
        &actions,
        "computer-symbolic",
        "Sprzęt i sterowniki",
        "Karty i oprogramowanie urządzeń",
        move || {
            w.nav.push(&hardware_page(&w));
        },
    );
    let w = win.clone();
    link(
        &actions,
        "emblem-ok-symbolic",
        "Sprawdź system",
        "Biblioteki, pulpit i ekran logowania",
        move || check_health(&w),
    );
    body.append(&actions);
    page("Zaawansowane", &body)
}
