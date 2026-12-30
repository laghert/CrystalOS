//! Przywracanie plików z codziennych migawek. Migawka to zwykłe katalogi tylko do odczytu z
//! zachowanymi prawami, więc własne pliki kopiuje się bez uprawnień roota.

use crate::{Win, button, page, row, system};
use adw::prelude::*;
use crystalos_ui::theme;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const SNAPSHOTS: &str = "/var/home/.snapshots";
/// Tu trafiają kopie: obok oryginałów, nigdy na nich.
const RESTORED: &str = "Przywrócone";

pub fn open(win: &Rc<Win>) {
    let root = std::env::var_os("CRYSTALOS_SNAPSHOTS").map_or_else(|| PathBuf::from(SNAPSHOTS), PathBuf::from);
    let home = gtk::glib::home_dir();
    let prefs = adw::PreferencesPage::new();
    let group = adw::PreferencesGroup::builder()
        .title("Migawki")
        .description("Codzienne kopie Twoich plików, najnowsze na górze. Kopie trafiają do folderu „Przywrócone” i niczego nie nadpisują. Migawki nie chronią przed awarią dysku.")
        .build();
    prefs.add(&group);
    let found = system::snapshots(&root, &home);
    if found.is_empty() {
        row(&group, "", "Nie ma jeszcze migawek", "Powstają raz dziennie. Nie ma ich, gdy katalog domowy jest na osobnej partycji innej niż Btrfs z instalatora.");
    }
    for snapshot in found {
        let r = row(&group, "", &snapshot.date, "");
        let (w, s) = (win.clone(), snapshot.clone());
        button(&r, "Przeglądaj", Some("flat")).connect_clicked(move |_| {
            let launcher = gtk::FileLauncher::new(Some(&gtk::gio::File::for_path(&s.home)));
            let w2 = w.clone();
            launcher.launch(Some(&w.window), gtk::gio::Cancellable::NONE, move |result| {
                if let Err(e) = result {
                    tell(&w2, "Nie udało się otworzyć", e.message(), None);
                }
            });
        });
        for (label, folders) in [("Pliki…", false), ("Folder…", true)] {
            let (w, s) = (win.clone(), snapshot.clone());
            button(&r, label, None).connect_clicked(move |_| pick(&w, s.clone(), folders));
        }
    }
    win.nav.push(&page("Przywracanie plików", &prefs));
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
        let waiting = adw::AlertDialog::new(Some("Kopiuję…"), Some("Duże foldery mogą potrwać."));
        waiting.set_can_close(false);
        waiting.present(Some(&win.window));
        let target = into.clone();
        let result = gtk::gio::spawn_blocking(move || system::restore(&snapshot, &paths, &target))
            .await
            .unwrap_or_else(|_| Err("Kopiowanie się przerwało.".into()));
        waiting.force_close();
        match result {
            Ok(folder) => tell(&win, "Przywrócono", &format!("Kopie są w {}", folder.display()), Some(&folder)),
            Err(e) => tell(&win, "Nie udało się przywrócić", &e, None),
        }
    });
}

fn tell(win: &Rc<Win>, title: &str, body: &str, folder: Option<&Path>) {
    let dialog = adw::AlertDialog::new(Some(title), Some(&theme::escape(body)));
    dialog.set_body_use_markup(true);
    dialog.add_response("ok", "OK");
    if let Some(folder) = folder {
        dialog.add_response("open", "Otwórz folder");
        let (folder, window) = (folder.to_path_buf(), win.window.clone());
        dialog.connect_response(Some("open"), move |_, _| {
            let launcher = gtk::FileLauncher::new(Some(&gtk::gio::File::for_path(&folder)));
            launcher.launch(Some(&window), gtk::gio::Cancellable::NONE, |_| {});
        });
    }
    dialog.present(Some(&win.window));
}
