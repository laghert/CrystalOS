//! Quartz: aktualizacje, sprzęt i naprawy w jednym oknie.

mod restore;
mod system;

use adw::prelude::*;
use crystalos_ui::{Cancel, Event, TaskView, spawn, theme};
use std::path::Path;
use std::rc::Rc;
use system::{Class, Deployment, Status};

const HELPER: &str = "/usr/libexec/crystalos/system-action";
const HEALTH: &str = "/usr/lib/greenboot/check/required.d/50-crystalos.sh";
const FAILURE: &str = "/var/lib/crystalos/last-failure";
const FIRSTBOOT: &str = "crystal-firstboot";
const SKEL: &str = "/etc/skel/.config/crystalde";
const BLOCKED: &str = "/var/lib/crystalos/update-blocked";

struct Win {
    window: adw::ApplicationWindow,
    nav: adw::NavigationView,
}

fn main() -> gtk::glib::ExitCode {
    // Argument pochodzi z akcji wpisu .desktop (wyszukiwarka, dock). Osobna instancja, żeby
    // działał także przy już otwartym oknie.
    let request = std::env::args().nth(1);
    let app = adw::Application::builder()
        .application_id("dev.crystalos.Quartz")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_startup(|_| theme::install(false));
    app.connect_activate(move |app| {
        let nav = adw::NavigationView::new();
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Quartz")
            .default_width(720)
            .default_height(700)
            .width_request(360)
            .height_request(360)
            .content(&nav)
            .build();
        let win = Rc::new(Win { window, nav });
        win.nav.add(&home(&win));
        win.window.present();
        match request.as_deref() {
            Some("update-system") => run(&win, "Aktualizowanie systemu", &[helper("upgrade")]),
            Some("update-apps") => run(&win, "Aktualizowanie programów", &app_updates()),
            Some("check") => run(&win, "Sprawdzanie systemu", &[argv(&[HEALTH])]),
            _ => {}
        }
    });
    app.run_with_args::<&str>(&[])
}

fn page(title: &str, content: &impl IsA<gtk::Widget>) -> adw::NavigationPage {
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(content));
    adw::NavigationPage::builder()
        .title(title)
        .child(&view)
        .build()
}

fn row(group: &adw::PreferencesGroup, title: &str, subtitle: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(theme::escape(title))
        .subtitle(theme::escape(subtitle))
        .build();
    group.add(&row);
    row
}

fn button(row: &adw::ActionRow, label: &str, class: Option<&str>) -> gtk::Button {
    let button = gtk::Button::builder()
        .label(label)
        .valign(gtk::Align::Center)
        .build();
    if let Some(c) = class {
        button.add_css_class(c);
    }
    row.add_suffix(&button);
    button
}

/// Przycisk, który po potwierdzeniu uruchamia polecenia z widokiem postępu.
fn action(
    win: &Rc<Win>,
    row: &adw::ActionRow,
    label: &str,
    title: &'static str,
    commands: Vec<Vec<String>>,
) {
    let (win, commands) = (win.clone(), Rc::new(commands));
    button(row, label, None).connect_clicked(move |_| run(&win, title, &commands));
}

fn helper(verb: &str) -> Vec<String> {
    vec!["pkexec".into(), HELPER.into(), verb.into()]
}

fn argv(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn run(win: &Rc<Win>, title: &'static str, commands: &[Vec<String>]) {
    let progress = TaskView::new();
    let clamp = adw::Clamp::builder()
        .maximum_size(640)
        .child(&progress.root)
        .margin_start(20)
        .margin_end(20)
        .build();
    let cancel = Cancel::default();
    let shown = page(title, &clamp);
    // Przerwana aktualizacja (zwłaszcza oprogramowania sprzętu) może narobić szkód, więc dopóki
    // coś działa, nie da się cofnąć.
    shown.set_can_pop(false);
    let (c, w) = (cancel.clone(), win.clone());
    shown.connect_hidden(move |_| {
        c.cancel();
        w.nav.replace(&[home(&w)]);
    });
    win.nav.push(&shown);
    let commands = commands.to_vec();
    let restart = commands.iter().any(|c| c.iter().any(|a| a == HELPER));
    glib_spawn(async move {
        let mut failed = false;
        for (i, command) in commands.iter().enumerate() {
            progress.set_step(title, i as f64 / commands.len() as f64);
            let rx = spawn(command, None, &cancel);
            while let Ok(event) = rx.recv().await {
                match event {
                    Event::Line(line) => progress.log(&line),
                    Event::Exit(ok) => {
                        // Błąd jednego źródła (np. Flatpak bez sieci) nie pomija pozostałych.
                        failed |= !ok;
                        break;
                    }
                }
            }
        }
        if failed {
            progress.set_step("Nie udało się. Szczegóły poniżej.", 1.0);
            progress.show_log();
        } else if restart {
            progress.set_step("Gotowe. Nowa wersja zacznie działać po ponownym uruchomieniu.", 1.0);
        } else {
            progress.set_step("Gotowe", 1.0);
        }
        shown.set_can_pop(true);
    });
}

fn glib_spawn(future: impl std::future::Future<Output = ()> + 'static) {
    gtk::glib::spawn_future_local(future);
}

fn describe(d: &Deployment) -> String {
    let date = gtk::glib::DateTime::from_unix_local(d.timestamp as i64)
        .ok()
        .filter(|_| d.timestamp > 0)
        .and_then(|t| t.format("%d.%m.%Y %H:%M").ok());
    match date {
        Some(date) => format!("{} z {date}", d.version),
        None => d.version.clone(),
    }
}

fn system_group(win: &Rc<Win>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title("System").build();
    // „rpm-ostree status” potrafi trwać kilka sekund (budzi usługę), a okno ma się pokazać od razu.
    let waiting = adw::ActionRow::builder().title("Sprawdzam stan systemu…").build();
    group.add(&waiting);
    let (win, shown) = (win.clone(), group.clone());
    glib_spawn(async move {
        let status = gtk::gio::spawn_blocking(Status::read)
            .await
            .unwrap_or_else(|_| Err("Odczyt stanu systemu się przerwał.".into()));
        shown.remove(&waiting);
        match status {
            Ok(status) => fill_system(&win, &shown, &status),
            Err(e) => {
                row(&shown, "Nie można odczytać stanu systemu", &e);
            }
        }
    });
    group
}

fn fill_system(win: &Rc<Win>, group: &adw::PreferencesGroup, status: &Status) {
    if let Ok(failure) = std::fs::read_to_string(FAILURE) {
        let r = row(
            group,
            "Ostatnia aktualizacja została cofnięta",
            failure.trim(),
        );
        r.add_prefix(&gtk::Image::from_icon_name("dialog-warning-symbolic"));
    }
    if let Some(d) = status.booted() {
        // Adres obrazu jest dla obsługi technicznej, nie do czytania: zostaje w podpowiedzi.
        row(group, "Zainstalowana wersja", &describe(d))
            .set_tooltip_text(Some(d.image()));
    }
    if let Some(d) = status.staged() {
        let r = row(group, "Nowa wersja czeka na restart", &describe(d));
        action(
            win,
            &r,
            "Uruchom ponownie",
            "Restart",
            vec![argv(&["systemctl", "reboot"])],
        );
    }
    let r = row(
        group,
        "Aktualizacja systemu",
        "Pobiera nową wersję. Zacznie działać po restarcie.",
    );
    action(
        win,
        &r,
        "Aktualizuj",
        "Aktualizowanie systemu",
        vec![helper("upgrade")],
    );
    let extra = status.extra_packages();
    if !extra.is_empty() {
        let blocked = Path::new(BLOCKED).exists();
        let note = if blocked {
            "Ostatnia aktualizacja się nie udała. Któryś z nich może ją blokować."
        } else {
            "Zostają przy aktualizacjach. Gdy któryś je zablokuje, tu go usuniesz."
        };
        let r = row(
            group,
            &format!("Doinstalowane pakiety: {}", extra.join(", ")),
            note,
        );
        if blocked {
            r.add_prefix(&gtk::Image::from_icon_name("dialog-warning-symbolic"));
        }
        let w = win.clone();
        let list = extra.join(", ");
        button(&r, "Usuń i zaktualizuj", Some("destructive-action")).connect_clicked(move |_| {
            let dialog = adw::AlertDialog::new(
                Some("Usunąć doinstalowane pakiety?"),
                Some(&format!(
                    "Znikną: {list}. Twoje pliki zostają, a pakiety możesz potem zainstalować ponownie."
                )),
            );
            dialog.add_responses(&[("no", "Anuluj"), ("yes", "Usuń i zaktualizuj")]);
            dialog.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
            let win = w.clone();
            dialog.connect_response(Some("yes"), move |_, _| {
                run(&win, "Aktualizowanie systemu", &[helper("upgrade-clean")]);
            });
            dialog.present(Some(&w.window));
        });
    }
    if let Some(d) = status.previous() {
        let r = row(group, "Wróć do poprzedniej wersji", &describe(d));
        action(
            win,
            &r,
            "Przywróć",
            "Przywracanie poprzedniej wersji",
            vec![helper("rollback")],
        );
    }
}

fn apps_group(win: &Rc<Win>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title("Programy").build();
    let r = row(
        &group,
        "Aktualizacje programów",
        "Programy CrystalOS, Flatpak oraz programy zainstalowane przez Amethyst.",
    );
    action(
        win,
        &r,
        "Aktualizuj",
        "Aktualizowanie programów",
        app_updates(),
    );
    // Ekran pierwszego startu po „Nie przypominaj” nie pokazuje się sam; stąd można do niego wrócić.
    if std::process::Command::new(FIRSTBOOT).arg("--pending").status().is_ok_and(|s| s.success()) {
        let r = row(
            &group,
            "Dokończ instalację",
            "Nie wszystkie rzeczy wybrane w instalatorze są pobrane.",
        );
        button(&r, "Otwórz", None).connect_clicked(|_| {
            // Odbiornik można porzucić: wątek i tak doczeka końca procesu.
            drop(spawn(&argv(&[FIRSTBOOT]), None, &Cancel::default()));
        });
    }
    group
}

fn app_updates() -> Vec<Vec<String>> {
    vec![
        helper("apps-update"),
        argv(&["flatpak", "update", "--noninteractive"]),
        argv(&["amethyst", "update"]),
    ]
}

fn hardware_group(win: &Rc<Win>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("Sprzęt i sterowniki")
        .build();
    for d in system::devices(Path::new("/sys/bus/pci/devices")) {
        let kind = match d.class {
            Class::Graphics => "Karta graficzna",
            Class::Network => "Karta sieciowa",
        };
        let driver = d
            .driver
            .as_deref()
            .map_or("brak sterownika".into(), |n| format!("sterownik {n}"));
        let mut text = format!(
            "{} ({:04x}:{:04x}), {driver}",
            d.vendor_name(),
            d.vendor,
            d.product
        );
        if let Some(advice) = d.advice() {
            text = format!("{text}\n{advice}");
        }
        let r = row(&group, kind, &text);
        let icon = if d.advice().is_some() {
            "dialog-warning-symbolic"
        } else {
            "object-select-symbolic"
        };
        r.add_prefix(&gtk::Image::from_icon_name(icon));
    }
    let r = row(
        &group,
        "Oprogramowanie sprzętu",
        "Aktualizacje BIOS-u i urządzeń od producentów (fwupd).",
    );
    action(
        win,
        &r,
        "Sprawdź",
        "Aktualizowanie oprogramowania sprzętu",
        // Kod 2 znaczy u fwupdmgr „nie ma nic do zrobienia”, a nie błąd.
        ["refresh --force", "update --assume-yes --no-reboot-check"]
            .map(|args| {
                argv(&[
                    "sh",
                    "-c",
                    &format!("fwupdmgr {args}; c=$?; [ $c -eq 2 ] || exit $c"),
                ])
            })
            .to_vec(),
    );
    group
}

fn repair_group(win: &Rc<Win>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("Naprawa")
        .description("Nieudaną aktualizację system cofa sam. Tu naprawisz resztę.")
        .build();
    let r = row(
        &group,
        "Sprawdź system",
        "Biblioteki, pulpit i ekran logowania.",
    );
    action(
        win,
        &r,
        "Sprawdź",
        "Sprawdzanie systemu",
        vec![argv(&[HEALTH])],
    );
    let r = row(
        &group,
        "Przywróć pliki",
        "Skasowane lub zmienione pliki z codziennych migawek.",
    );
    let w = win.clone();
    button(&r, "Pokaż", None).connect_clicked(move |_| restore::open(&w));
    let r = row(
        &group,
        "Przywróć domyślny pulpit",
        "Obecne ustawienia zostaną zapisane w kopii.",
    );
    let w = win.clone();
    button(&r, "Przywróć", Some("destructive-action")).connect_clicked(move |_| {
        let dialog = adw::AlertDialog::new(
            Some("Przywrócić domyślny pulpit?"),
            Some("Panel, skróty i tapety wrócą do ustawień początkowych po ponownym zalogowaniu."),
        );
        dialog.add_responses(&[("no", "Anuluj"), ("yes", "Przywróć")]);
        dialog.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
        let win = w.clone();
        dialog.connect_response(Some("yes"), move |_, _| {
            let config = gtk::glib::user_config_dir();
            let stamp = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
            let (title, body) = match system::reset_desktop(&config, Path::new(SKEL), stamp) {
                Ok(Some(backup)) => (
                    "Przywrócono",
                    format!(
                        "Wyloguj się, żeby zobaczyć zmiany. Kopia: {}",
                        backup.display()
                    ),
                ),
                Ok(None) => (
                    "Nic do zrobienia",
                    "Pulpit ma już ustawienia domyślne.".into(),
                ),
                Err(e) => ("Nie udało się", e.to_string()),
            };
            let done = adw::AlertDialog::new(Some(title), Some(&body));
            done.add_response("ok", "OK");
            done.present(Some(&win.window));
        });
        dialog.present(Some(&w.window));
    });
    group
}

fn home(win: &Rc<Win>) -> adw::NavigationPage {
    let prefs = adw::PreferencesPage::new();
    prefs.add(&system_group(win));
    prefs.add(&apps_group(win));
    prefs.add(&hardware_group(win));
    prefs.add(&repair_group(win));
    page("Quartz", &prefs)
}
