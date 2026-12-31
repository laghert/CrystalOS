//! Ekran pierwszego startu: pobiera aplikacje i zaplecza wybrane w instalatorze.
//! Działa jako zwykły użytkownik. Można go pominąć; niedokończone zadania wrócą.

use adw::prelude::*;
use crystalos_core::catalog::Catalog;
use crystalos_ui::{Cancel, Event, TaskView, spawn};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

const FLATHUB: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";

#[derive(Deserialize, Default)]
struct Wanted {
    #[serde(default)]
    compat: Vec<String>,
    #[serde(default)]
    apps: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct State {
    #[serde(default)]
    done: Vec<String>,
    #[serde(default)]
    dismissed: bool,
}

#[derive(Clone)]
struct Job {
    id: String,
    title: String,
    commands: Vec<Vec<String>>,
}

fn argv(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn jobs(catalog: &Catalog, wanted: &Wanted) -> Vec<Job> {
    let mut out = Vec::new();
    for id in &wanted.apps {
        let Some(app) = catalog.app(id) else { continue };
        let commands = if let Some(f) = &app.flatpak {
            vec![
                argv(&[
                    "flatpak",
                    "remote-add",
                    "--user",
                    "--if-not-exists",
                    "flathub",
                    FLATHUB,
                ]),
                argv(&[
                    "flatpak",
                    "install",
                    "--user",
                    "--noninteractive",
                    "--or-update",
                    "flathub",
                    f,
                ]),
            ]
        } else if let Some(url) = &app.appimage {
            // Nazwa pochodzi z wbudowanego katalogu, nie od użytkownika.
            let script = r#"set -e; d="$HOME/Applications"; mkdir -p "$d"; curl -fL --proto =https -o "$d/$1.part" "$2"; mv "$d/$1.part" "$d/$1.AppImage"; amethyst install "$d/$1.AppImage""#;
            vec![argv(&["sh", "-c", script, "sh", &app.name, url])]
        } else {
            continue;
        };
        out.push(Job {
            id: format!("app:{id}"),
            title: app.name.clone(),
            commands,
        });
    }
    for id in &wanted.compat {
        // AppImage nie wymaga niczego do pobrania.
        if let Some(c) = catalog.compat(id).filter(|c| c.download > 0) {
            out.push(Job {
                id: format!("compat:{id}"),
                title: c.name.clone(),
                commands: vec![argv(&["amethyst", "setup", id])],
            });
        }
    }
    out
}

fn state_path() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        .join(".local/state/crystalos/firstboot.json")
}

fn load_state() -> State {
    std::fs::read_to_string(state_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_state(s: &State) {
    let path = state_path();
    let result = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&path, serde_json::to_string(s).expect("stan")));
    if let Err(e) = result {
        eprintln!("nie zapisano stanu: {e}");
    }
}

fn online() -> bool {
    std::process::Command::new("nmcli")
        .args(["-t", "-f", "CONNECTIVITY", "general"])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "full")
}

/// Sieć po zalogowaniu potrafi wstać chwilę później niż pulpit.
fn wait_online() -> bool {
    for _ in 0..15 {
        if online() {
            return true;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    false
}

fn notify(title: &str, body: &str) {
    let _ = std::process::Command::new("notify-send")
        .args(["--app-name=CrystalOS", "--icon=folder-download", title, body])
        .status();
}

/// Pobiera bez okna; `true`, gdy udało się wszystko.
fn download_quietly(jobs: &[Job]) -> bool {
    let names: Vec<&str> = jobs.iter().map(|j| j.title.as_str()).collect();
    let names = names.join(", ");
    notify("Pobieram wybrane programy", &names);
    let mut all = true;
    for job in jobs {
        let ok = job.commands.iter().all(|c| {
            std::process::Command::new(&c[0])
                .args(&c[1..])
                .status()
                .is_ok_and(|s| s.success())
        });
        if ok {
            let mut state = load_state();
            state.done.push(job.id.clone());
            save_state(&state);
        }
        all &= ok;
    }
    if all {
        notify("Programy są gotowe", &names);
    }
    all
}

/// Czy jeszcze czekać na kreator pulpitu. Zapas czasu jest po to, żeby zdążył się otworzyć.
fn keep_waiting(done: bool, running: bool, waited: Duration) -> bool {
    !done && (running || waited < Duration::from_secs(20))
}

/// CrystalDE przy pierwszym logowaniu otwiera własny kreator. Nasze okno pokazujemy dopiero po
/// nim, żeby nie leżały jedno na drugim.
fn wait_for_desktop_setup() {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if !desktop.to_lowercase().contains("crystal") {
        return;
    }
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let config =
        std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
    let done = config.join("crystalde/setup_done");
    let start = Instant::now();
    loop {
        let running = std::process::Command::new("pgrep")
            .args(["-f", "crystal-control --setup"])
            .output()
            .is_ok_and(|o| o.status.success());
        if !keep_waiting(done.exists(), running, start.elapsed()) {
            return;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

fn main() -> gtk::glib::ExitCode {
    let autostart = std::env::args().any(|a| a == "--autostart");
    let config = std::env::var("CRYSTALOS_FIRSTBOOT")
        .unwrap_or_else(|_| "/etc/crystalos/firstboot.json".into());
    let wanted: Wanted = std::fs::read_to_string(&config)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let state = load_state();
    let pending: Vec<Job> = jobs(&Catalog::builtin(), &wanted)
        .into_iter()
        .filter(|j| !state.done.contains(&j.id))
        .collect();
    // Dla Quartz: czy zostało coś do pobrania (kod wyjścia 0 = tak).
    if std::env::args().any(|a| a == "--pending") {
        return if pending.is_empty() { gtk::glib::ExitCode::FAILURE } else { gtk::glib::ExitCode::SUCCESS };
    }
    if pending.is_empty() || (autostart && state.dismissed) {
        return gtk::glib::ExitCode::SUCCESS;
    }
    if autostart {
        wait_for_desktop_setup();
        // Wybór zapadł już w instalatorze, więc nie pytamy drugi raz: pobieramy po cichu.
        // Okno pojawia się tylko, gdy nie ma sieci albo coś się nie udało.
        if wait_online() && download_quietly(&pending) {
            return gtk::glib::ExitCode::SUCCESS;
        }
    }
    // Po nieudanej próbie w tle w oknie zostaje tylko to, czego brakuje.
    let done = load_state().done;
    let pending: Vec<Job> = pending.into_iter().filter(|j| !done.contains(&j.id)).collect();
    let app = adw::Application::builder()
        .application_id("dev.crystalos.FirstBoot")
        .build();
    app.connect_startup(|_| crystalos_ui::theme::install(false));
    let pending = Rc::new(pending);
    app.connect_activate(move |app| window(app, pending.clone()));
    app.run_with_args::<String>(&[])
}

fn window(app: &adw::Application, jobs: Rc<Vec<Job>>) {
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    let win = adw::ApplicationWindow::builder()
        .application(app)
        .title("Dokończ instalację CrystalOS")
        .default_width(640)
        .default_height(560)
        .content(&view)
        .build();
    let cancel = Cancel::default();
    let c = cancel.clone();
    win.connect_close_request(move |_| {
        c.cancel();
        gtk::glib::Propagation::Proceed
    });
    welcome(&view, &win, jobs, cancel, None);
    win.present();
}

fn pill(label: &str, class: &str) -> gtk::Button {
    gtk::Button::builder()
        .label(label)
        .css_classes(["pill", class])
        .halign(gtk::Align::Center)
        .build()
}

fn welcome(
    view: &adw::ToolbarView,
    win: &adw::ApplicationWindow,
    jobs: Rc<Vec<Job>>,
    cancel: Cancel,
    problem: Option<&str>,
) {
    let buttons = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let start = pill(
        if problem.is_some() {
            "Spróbuj ponownie"
        } else {
            "Pobierz teraz"
        },
        "suggested-action",
    );
    let later = pill("Później", "flat");
    let never = pill("Nie przypominaj", "flat");
    for b in [&start, &later, &never] {
        buttons.append(b);
    }
    let names: Vec<&str> = jobs.iter().map(|j| j.title.as_str()).collect();
    let description = format!(
        "{}{}\n\nPóźniej wrócisz tu z programu Quartz: „Dokończ instalację”.",
        problem.map(|p| format!("{p}\n\n")).unwrap_or_default(),
        names.join(", ")
    );
    let status = adw::StatusPage::builder()
        .icon_name(if problem.is_some() {
            "network-offline-symbolic"
        } else {
            "folder-download-symbolic"
        })
        .title("Zostało kilka rzeczy do pobrania")
        .description(gtk::glib::markup_escape_text(&description))
        .child(&buttons)
        .build();
    view.set_content(Some(&status));
    let w = win.clone();
    later.connect_clicked(move |_| w.close());
    let w = win.clone();
    never.connect_clicked(move |_| {
        let mut s = load_state();
        s.dismissed = true;
        save_state(&s);
        w.close();
    });
    let (view, win) = (view.clone(), win.clone());
    start.connect_clicked(move |_| {
        if online() {
            run(&view, &win, jobs.clone(), cancel.clone());
        } else {
            welcome(
                &view,
                &win,
                jobs.clone(),
                cancel.clone(),
                Some("Brak internetu. Połącz się z siecią i spróbuj ponownie."),
            );
        }
    });
}

fn run(view: &adw::ToolbarView, win: &adw::ApplicationWindow, jobs: Rc<Vec<Job>>, cancel: Cancel) {
    let progress = TaskView::new();
    let skip = pill("Pomiń na razie", "flat");
    progress.root.append(&skip);
    let clamp = adw::Clamp::builder()
        .child(&progress.root)
        .margin_start(16)
        .margin_end(16)
        .build();
    view.set_content(Some(&clamp));
    let w = win.clone();
    skip.connect_clicked(move |_| w.close());
    let (view, win) = (view.clone(), win.clone());
    gtk::glib::spawn_future_local(async move {
        let mut failed = Vec::new();
        // Ostatnia linia z nieudanego polecenia: bez niej nie wiadomo, czy to sieć, czy np. brak miejsca.
        let mut reason = String::new();
        for (i, job) in jobs.iter().enumerate() {
            progress.set_step(
                &format!("{} ({} z {})", job.title, i + 1, jobs.len()),
                i as f64 / jobs.len() as f64,
            );
            let mut ok = true;
            let mut last = String::new();
            for command in &job.commands {
                let rx = spawn(command, None, &cancel);
                while let Ok(ev) = rx.recv().await {
                    match ev {
                        Event::Line(l) => {
                            progress.log(&l);
                            if !l.trim().is_empty() {
                                last = l;
                            }
                        }
                        Event::Exit(success) => {
                            ok = success;
                            break;
                        }
                    }
                }
                if !ok || !win.is_visible() {
                    break;
                }
            }
            // Okno zamknięte w trakcie: zadanie zostaje na następny raz.
            if !win.is_visible() {
                return;
            }
            if ok {
                let mut s = load_state();
                s.done.push(job.id.clone());
                save_state(&s);
            } else {
                reason = format!("{}: {}", job.title, last.trim());
                failed.push(job.clone());
            }
        }
        if failed.is_empty() {
            let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            buttons.set_halign(gtk::Align::Center);
            let open_quartz = pill("Otwórz Quartz", "flat");
            let w_q = win.clone();
            open_quartz.connect_clicked(move |_| {
                drop(spawn(&["quartz".to_string()], None, &Cancel::default()));
                w_q.close();
            });
            let close = pill("Zamknij", "suggested-action");
            let w = win.clone();
            close.connect_clicked(move |_| w.close());
            buttons.append(&open_quartz);
            buttons.append(&close);
            let tips = "Co warto wiedzieć na start:\n• LStore — pobieranie nowych programów.\n• Amethyst — instalowanie plików .exe, .deb, .rpm i AppImage.\n• Quartz — aktualizacje, kopie plików na dysk zewnętrzny oraz diagnostyka.";
            view.set_content(Some(
                &adw::StatusPage::builder()
                    .icon_name("object-select-symbolic")
                    .title("Wszystko gotowe")
                    .description(tips)
                    .child(&buttons)
                    .build(),
            ));
        } else {
            welcome(
                &view,
                &win,
                Rc::new(failed),
                cancel,
                Some(&format!("Części rzeczy nie udało się pobrać.\n{reason}")),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_the_desktop_wizard() {
        let s = Duration::from_secs;
        assert!(keep_waiting(false, false, s(5)));
        assert!(keep_waiting(false, true, s(600)));
        assert!(!keep_waiting(false, false, s(21)));
        assert!(!keep_waiting(true, true, s(0)));
    }

    #[test]
    fn every_catalog_choice_maps_to_a_job() {
        let c = Catalog::builtin();
        let wanted = Wanted {
            apps: c.app.iter().map(|a| a.id.clone()).collect(),
            compat: c.compat.iter().map(|x| x.id.clone()).collect(),
        };
        let j = jobs(&c, &wanted);
        assert_eq!(j.len(), c.app.len() + c.compat.len() - 1);
        assert!(!j.iter().any(|j| j.id == "compat:appimage"));
    }
}
