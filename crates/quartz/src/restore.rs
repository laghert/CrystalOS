//! Przywracanie plików z codziennych migawek. Migawka to zwykłe katalogi tylko do odczytu z
//! zachowanymi prawami, więc własne pliki kopiuje się bez uprawnień roota.

use crate::{Win, backup, diagnostics, head, info, system};
use calcite::dialog::{AlertDialog, ResponseAppearance};
use calcite::ui::{self, Kind};
use gtk::prelude::*;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const SNAPSHOTS: &str = "/var/home/.snapshots";
/// Tu trafiają kopie: obok oryginałów, nigdy na nich.
const RESTORED: &str = "Przywrócone";
/// Tyle dni mieści się na osi.
const DAYS: usize = 7;

pub fn found() -> Vec<system::Snapshot> {
    let root = std::env::var_os("CRYSTALOS_SNAPSHOTS").map_or_else(|| PathBuf::from(SNAPSHOTS), PathBuf::from);
    system::snapshots(&root, &gtk::glib::home_dir())
}

pub fn page(win: &Rc<Win>) -> gtk::Box {
    let body = ui::column(14);
    body.append(&head("Kopie plików", "Robią się same, raz dziennie. Nie chronią przed awarią dysku.", None));
    body.append(&external_backup_card(win));
    let mut snapshots = found();
    if snapshots.is_empty() {
        body.append(&ui::empty_state(
            "document-open-recent-symbolic",
            "Nie ma jeszcze kopii lokalnych",
            "Powstają raz dziennie. Nie ma ich, gdy katalog domowy jest na osobnej partycji innej niż Btrfs z instalatora.",
        ));
        return body;
    }
    snapshots.truncate(DAYS);
    let line = ui::row(4);
    line.set_homogeneous(true);
    line.add_css_class("cl-card");
    let holder = ui::column(14);
    let mut first: Option<gtk::ToggleButton> = None;
    // od najstarszej po lewej
    for snapshot in snapshots.iter().rev() {
        let day = snapshot.date.get(0..5).unwrap_or(&snapshot.date);
        let button = gtk::ToggleButton::builder().label(day).css_classes(["q-day"]).build();
        match &first {
            Some(group) => button.set_group(Some(group)),
            None => first = Some(button.clone()),
        }
        let (w, s, holder) = (win.clone(), snapshot.clone(), holder.clone());
        button.connect_toggled(move |b| {
            if b.is_active() {
                fill(&w, &holder, &s);
            }
        });
        line.append(&button);
    }
    body.append(&line);
    body.append(&holder);
    if let Some(newest) = line.last_child().and_downcast::<gtk::ToggleButton>() {
        newest.set_active(true);
    }
    body
}

/// Foldery z wybranego dnia i wybór pojedynczych rzeczy.
fn fill(win: &Rc<Win>, holder: &gtk::Box, snapshot: &system::Snapshot) {
    while let Some(child) = holder.first_child() {
        holder.remove(&child);
    }
    holder.append(&ui::label(&snapshot.date, "cl-section"));
    let group = ui::group();
    let mut folders: Vec<PathBuf> = std::fs::read_dir(&snapshot.home)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    folders.sort();
    for folder in folders.into_iter().take(8) {
        let name = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let button = ui::button("Przywróć", Kind::Tonal);
        button.add_css_class("small");
        let (w, s) = (win.clone(), snapshot.clone());
        button.connect_clicked(move |_| copy(&w, s.clone(), vec![folder.clone()]));
        ui::push(&group, &ui::item(Some(ui::tile("folder-symbolic", "blue", 32).upcast_ref()), &name, "", Some(button.upcast_ref())));
    }
    holder.append(&group);
    let actions = ui::row(8);
    for (label, folders) in [("Wybierz pliki…", false), ("Wybierz folder…", true)] {
        let button = ui::button(label, Kind::Tonal);
        let (w, s) = (win.clone(), snapshot.clone());
        button.connect_clicked(move |_| pick(&w, s.clone(), folders));
        actions.append(&button);
    }
    let browse = ui::button("Przeglądaj kopię", Kind::Ghost);
    let (w, home) = (win.clone(), snapshot.home.clone());
    browse.connect_clicked(move |_| {
        let launcher = gtk::FileLauncher::new(Some(&gtk::gio::File::for_path(&home)));
        let w2 = w.clone();
        launcher.launch(Some(&w.window), gtk::gio::Cancellable::NONE, move |result| {
            if let Err(e) = result {
                info(&w2, "Nie udało się otworzyć", e.message());
            }
        });
    });
    actions.append(&browse);
    holder.append(&actions);
}

fn pick(win: &Rc<Win>, snapshot: system::Snapshot, folders: bool) {
    let dialog = gtk::FileDialog::builder()
        .title(format!("Co przywrócić z {}?", snapshot.date))
        .initial_folder(&gtk::gio::File::for_path(&snapshot.home))
        .accept_label("Przywróć")
        .modal(true)
        .build();
    let win2 = win.clone();
    let done = move |chosen: Result<gtk::gio::ListModel, gtk::glib::Error>| {
        // Błąd to zwykle zamknięcie okna wyboru.
        let Ok(chosen) = chosen else { return };
        let paths: Vec<PathBuf> = (0..chosen.n_items())
            .filter_map(|i| chosen.item(i).and_downcast::<gtk::gio::File>()?.path())
            .collect();
        copy(&win2, snapshot, paths);
    };
    if folders {
        dialog.select_multiple_folders(Some(&win.window), gtk::gio::Cancellable::NONE, done);
    } else {
        dialog.open_multiple(Some(&win.window), gtk::gio::Cancellable::NONE, done);
    }
}

fn copy(win: &Rc<Win>, snapshot: system::Snapshot, paths: Vec<PathBuf>) {
    let into = gtk::glib::home_dir().join(RESTORED);
    let win = win.clone();
    gtk::glib::spawn_future_local(async move {
        let waiting = gtk::Window::builder()
            .modal(true)
            .deletable(false)
            .transient_for(&win.window)
            .default_width(300)
            .css_classes(["cl-dialog"])
            .build();
        waiting.set_titlebar(Some(&gtk::Box::builder().visible(false).build()));
        let inner = ui::column(10);
        inner.set_margin_top(20);
        inner.set_margin_bottom(20);
        inner.append(&gtk::Spinner::builder().spinning(true).halign(gtk::Align::Center).build());
        inner.append(&gtk::Label::new(Some("Kopiuję… Duże foldery mogą potrwać.")));
        waiting.set_child(Some(&inner));
        waiting.present();
        let target = into.clone();
        let result = gtk::gio::spawn_blocking(move || system::restore(&snapshot, &paths, &target))
            .await
            .unwrap_or_else(|_| Err("Kopiowanie się przerwało.".into()));
        waiting.destroy();
        match result {
            Ok(folder) => done(&win, &folder),
            Err(e) => info(&win, "Nie udało się przywrócić", &e),
        }
    });
}

fn done(win: &Rc<Win>, folder: &Path) {
    let dialog = AlertDialog::builder()
        .heading("Przywrócono")
        .body(format!("Kopie są w {}", folder.display()))
        .build();
    dialog.add_response("ok", "OK");
    dialog.add_response("open", "Otwórz folder");
    dialog.set_response_appearance("open", ResponseAppearance::Suggested);
    let (folder, window) = (folder.to_path_buf(), win.window.clone());
    dialog.connect_response(None, move |_, response| {
        if response == "open" {
            let launcher = gtk::FileLauncher::new(Some(&gtk::gio::File::for_path(&folder)));
            launcher.launch(Some(&window), gtk::gio::Cancellable::NONE, |_| {});
        }
    });
    dialog.present(Some(&win.window));
}

/// Karta kopii zapasowej na podłączony pendrive lub dysk zewnętrzny.
fn external_backup_card(win: &Rc<Win>) -> gtk::Box {
    let section = ui::column(6);
    section.append(&ui::label("Kopia na dysk zewnętrzny", "cl-caps"));
    let group = ui::group();
    let drives = backup::external_drives();
    if drives.is_empty() {
        let row = ui::item(
            Some(ui::tile("drive-removable-media-symbolic", "gray", 32).upcast_ref()),
            "Podłącz pendrive lub dysk USB",
            "Kopia zewnętrzna chroni Twoje Dokumenty, Obrazy, Muzykę i Wideo także przy awarii komputera.",
            None,
        );
        ui::push(&group, &row);
    } else {
        for drive in drives {
            let sub = if drive.avail_bytes > 0 {
                format!("Wolne: {}", diagnostics::format_bytes(drive.avail_bytes))
            } else {
                drive.path.display().to_string()
            };
            let button = ui::button("Zrób kopię", Kind::Tonal);
            button.add_css_class("small");
            let (w, d) = (win.clone(), drive.clone());
            button.connect_clicked(move |_| start_external_backup(&w, d.clone()));
            ui::push(
                &group,
                &ui::item(
                    Some(ui::tile("drive-removable-media-symbolic", "green", 32).upcast_ref()),
                    &drive.name,
                    &sub,
                    Some(button.upcast_ref()),
                ),
            );
        }
    }
    section.append(&group);
    section
}

fn start_external_backup(win: &Rc<Win>, drive: backup::Drive) {
    let folders = backup::user_folders(&gtk::glib::home_dir());
    if folders.is_empty() {
        return info(
            win,
            "Nie ma czego kopiować",
            "Nie znalazłem folderów Dokumenty, Obrazy, Muzyka ani Wideo w Twoim katalogu domowym.",
        );
    }
    let stamp = gtk::glib::DateTime::now_local()
        .and_then(|t| t.format("%Y-%m-%d"))
        .map_or_else(|_| "kopia".into(), |s| s.to_string());
    let dest = backup::backup_target(&drive.path, &stamp);
    let names: Vec<String> = folders
        .iter()
        .map(|p| p.file_name().unwrap_or_default().to_string_lossy().into_owned())
        .collect();
    let dialog = AlertDialog::builder()
        .heading("Skopiować pliki na dysk zewnętrzny?")
        .body(format!(
            "Zapiszę foldery ({}) do:\n{}\n\nPoprzednie kopie na tym dysku nie zostaną nadpisane.",
            names.join(", "),
            dest.display()
        ))
        .build();
    dialog.add_response("no", "Anuluj");
    dialog.add_response("yes", "Rozpocznij kopię");
    dialog.set_response_appearance("yes", ResponseAppearance::Suggested);
    let parent = win.window.clone();
    let win = win.clone();
    dialog.connect_response(None, move |_, response| {
        if response != "yes" {
            return;
        }
        let (win, dest, folders) = (win.clone(), dest.clone(), folders.clone());
        gtk::glib::spawn_future_local(async move {
            let waiting = gtk::Window::builder()
                .modal(true)
                .deletable(false)
                .transient_for(&win.window)
                .default_width(320)
                .css_classes(["cl-dialog"])
                .build();
            waiting.set_titlebar(Some(&gtk::Box::builder().visible(false).build()));
            let inner = ui::column(10);
            inner.set_margin_top(20);
            inner.set_margin_bottom(20);
            inner.append(&gtk::Spinner::builder().spinning(true).halign(gtk::Align::Center).build());
            inner.append(&gtk::Label::new(Some("Kopiuję na dysk zewnętrzny… Nie odłączaj go.")));
            waiting.set_child(Some(&inner));
            waiting.present();
            let dest_clone = dest.clone();
            let result = gtk::gio::spawn_blocking(move || -> Result<(), String> {
                std::fs::create_dir_all(&dest_clone).map_err(|e| e.to_string())?;
                for folder in &folders {
                    let out = std::process::Command::new("cp")
                        .args(["-rL", "--preserve=timestamps", "--"])
                        .args([folder, &dest_clone])
                        .output()
                        .map_err(|e| e.to_string())?;
                    if !out.status.success() {
                        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
                    }
                }
                Ok(())
            })
            .await
            .unwrap_or_else(|_| Err("Kopiowanie zostało przerwane.".into()));
            waiting.destroy();
            match result {
                Ok(()) => done(&win, &dest),
                Err(e) => info(&win, "Nie udało się skopiować", &e),
            }
        });
    });
    dialog.present(Some(&parent));
}
