//! Trzeci krok strony dysku: które pliki ze starego systemu zabrać na nowy.

use super::*;
use calcite::segmented::{Item as Tab, Segmented};
use crate::ui::{disk_step, refresh_next};
use crystalos_core::migrate::{self, Item, Kind, Scan, Target, Transfer};

#[derive(Default)]
pub struct Files {
    /// `None`, dopóki trwa szukanie.
    pub scan: Option<Result<Scan, String>>,
    picked: Vec<bool>,
    stash: Option<String>,
    scanning: bool,
    again: bool,
    /// Dla jakiego podziału dysku ustawiono domyślne zaznaczenia.
    disk: Option<Disk>,
}

impl Files {
    pub fn scanning(&self) -> bool {
        self.scan.is_none()
    }

    /// Czy jest o czym pytać. W trakcie szukania też, żeby nikt nie przeszedł dalej za wcześnie.
    pub fn worth_asking(&self) -> bool {
        match &self.scan {
            Some(Ok(s)) => !s.items.is_empty() || !s.locked.is_empty(),
            _ => true,
        }
    }

    fn selection(&self, disk: &Disk) -> Option<Transfer> {
        let Some(Ok(scan)) = &self.scan else { return None };
        let items: Vec<Item> = scan.items.iter().zip(&self.picked).filter(|(i, p)| **p && !migrate::kept_home(disk, &i.partition)).map(|(i, _)| i.clone()).collect();
        if items.is_empty() {
            return None;
        }
        let stash = targets(scan, &items, disk).into_iter().find(|t| Some(&t.partition) == self.stash.as_ref());
        Some(Transfer { items, stash })
    }
}

/// Na czym można odłożyć kopię przy takim wyborze.
fn targets(scan: &Scan, items: &[Item], disk: &Disk) -> Vec<Target> {
    scan.targets
        .iter()
        .filter(|t| {
            let probe = Transfer { items: items.to_vec(), stash: Some((*t).clone()) };
            // Sprawdzamy sam dysk docelowy; za duże pliki na FAT32 zgłosi dopiero „Dalej” z wyjaśnieniem.
            let manual = matches!(disk, Disk::Manual { efi, boot, root, .. } if [efi, boot, root].contains(&&t.partition));
            !manual && !migrate::destroyed(disk, &t.partition, &t.disk) && !probe.items.iter().any(|i| i.partition == t.partition)
        })
        .cloned()
        .collect()
}

fn bytes(n: u64) -> String {
    size(n.div_ceil(1 << 20))
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Desktop => "Pulpit",
        Kind::Documents => "Dokumenty",
        Kind::Downloads => "Pobrane",
        Kind::Pictures => "Zdjęcia",
        Kind::Music => "Muzyka",
        Kind::Videos => "Filmy",
        Kind::Loose => "Inne luźne pliki",
        Kind::Drive => "Pliki z dysku",
        Kind::Game => "Gra",
    }
}

/// Zmyślone dane do oglądania ekranu w trybie na sucho.
fn example() -> Scan {
    let item = |kind, name: &str, sub: &str, gb: u64| Item {
        kind,
        name: name.into(),
        sub: sub.into(),
        partition: "/dev/przyklad1".into(),
        disk: "/dev/przyklad1".into(),
        fs: "ntfs".into(),
        paths: Vec::new(),
        exclude: Vec::new(),
        files: 100,
        bytes: gb << 30,
        largest: 1 << 30,
        cloud: 0,
    };
    Scan {
        items: vec![
            item(Kind::Desktop, "Ola", "", 1),
            item(Kind::Documents, "Ola", "", 12),
            item(Kind::Downloads, "Ola", "", 8),
            item(Kind::Pictures, "Ola", "", 30),
            item(Kind::Loose, "Ola", "", 3),
            item(Kind::Game, "Portal 2", "Steam", 12),
            item(Kind::Game, "Fortnite", "Epic", 90),
        ],
        targets: vec![Target { partition: "/dev/przykladusb1".into(), disk: "/dev/przykladusb".into(), fs: "exfat".into(), label: "USB".into(), free_mb: 500_000, usb: true }],
        locked: Vec::new(),
    }
}

fn run_scan() -> Result<Scan, String> {
    let out = std::process::Command::new("sudo")
        .args(["-n", "/usr/bin/crystal-install-backend", "--scan"])
        .output()
        .map_err(|e| e.to_string())?;
    let mut error = String::from_utf8_lossy(&out.stderr).trim().to_string();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let v: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
        match v["type"].as_str() {
            Some("scan") => return serde_json::from_value(v["scan"].clone()).map_err(|e| e.to_string()),
            Some("error") => error = v["message"].as_str().unwrap_or_default().to_string(),
            _ => {}
        }
    }
    Err(error)
}

/// Szuka plików od nowa. Dwa szukania naraz montowałyby te same partycje, więc idą po kolei.
pub(super) fn rescan(ui: &Rc<Ui>) {
    {
        let mut f = ui.files.borrow_mut();
        f.scan = None;
        if f.scanning {
            f.again = true;
            return;
        }
        f.scanning = true;
    }
    show_files(ui);
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let found = if ui.live {
            gtk::gio::spawn_blocking(run_scan).await.unwrap_or_else(|_| Err("?".into()))
        } else {
            Ok(example())
        };
        let again = {
            let mut f = ui.files.borrow_mut();
            f.scanning = false;
            std::mem::take(&mut f.again)
        };
        if again {
            rescan(&ui);
            return;
        }
        {
            let mut f = ui.files.borrow_mut();
            f.picked = Vec::new();
            f.disk = None;
            f.scan = Some(found);
        }
        show_files(&ui);
        refresh_next(&ui);
    });
}

/// Domyślnie: wszystko oprócz gier. Z dysku na dane tylko wtedy, gdy ma zostać skasowany.
fn defaults(ui: &Ui) {
    let disk = ui.cfg.borrow().disk.clone();
    let mut f = ui.files.borrow_mut();
    if f.disk.as_ref() == Some(&disk) {
        return;
    }
    let picked = match &f.scan {
        Some(Ok(scan)) => scan
            .items
            .iter()
            .map(|i| i.kind != Kind::Game && (i.kind != Kind::Drive || migrate::destroyed(&disk, &i.partition, &i.disk)))
            .collect(),
        _ => Vec::new(),
    };
    f.picked = picked;
    f.disk = Some(disk);
}

/// Buduje ekran z tego, co znalazł skan, dla obecnego wyboru dysku.
pub fn show_files(ui: &Rc<Ui>) {
    let body = &ui.files_box;
    while let Some(child) = body.first_child() {
        body.remove(&child);
    }
    if ui.files.borrow().scanning() {
        body.append(&label(tr("Szukam Twoich plików na dyskach. To może potrwać kilka minut."), "c-subtitle"));
        body.append(&spinner());
        return;
    }
    defaults(ui);
    let state = ui.files.borrow();
    let scan = match &state.scan {
        Some(Ok(scan)) => scan,
        Some(Err(e)) => {
            body.append(&label(&trf("Nie udało się przejrzeć dysków, więc pliki nie zostaną przeniesione. {error}", &[("error", e)]), "c-badge-warn"));
            return;
        }
        None => return,
    };
    if !scan.locked.is_empty() {
        body.append(&label(&trf("⚠  Zaszyfrowane albo LVM, nie da się odczytać: {list}. Jeśli są tam Twoje pliki, zrób ich kopię w starym systemie.", &[("list", &scan.locked.join(", "))]), "c-badge-warn"));
    }
    if scan.items.iter().any(|i| i.cloud > 0) {
        body.append(&label(tr("⚠  Część plików jest tylko w chmurze OneDrive i nie ma ich na dysku. Nie skopiują się."), "c-badge-warn"));
    }

    // Stan pod listą: suma i ewentualnie dysk na kopię.
    let total = label("", "c-title");
    let stash = column(6);
    let (card_files, list) = card(tr("Znalezione pliki"), "folder-symbolic", "blue");
    list.add_css_class("c-pad");
    list.set_spacing(4);
    let games = column(4);
    let many_users = scan.items.iter().filter(|i| i.kind == Kind::Documents).count() > 1;
    let disk = ui.cfg.borrow().disk.clone();
    for (n, item) in scan.items.iter().enumerate().filter(|(_, i)| !migrate::kept_home(&disk, &i.partition)) {
        let mut title = match item.kind {
            Kind::Game => format!("{} ({})", item.name, item.sub),
            Kind::Drive => format!("{} {}", tr(kind_name(item.kind)), item.name),
            _ => tr(kind_name(item.kind)).to_string(),
        };
        if many_users && !matches!(item.kind, Kind::Game | Kind::Drive) {
            title = format!("{title} — {}", item.name);
        }
        let place = if migrate::destroyed(&disk, &item.partition, &item.disk) { tr("na kasowanym dysku") } else { tr("zostaje też na starym dysku") };
        let check = gtk::CheckButton::builder().label(format!("{title}  •  {}  •  {place}", bytes(item.bytes))).active(state.picked[n]).build();
        let u = ui.clone();
        let (total, stash) = (total.clone(), stash.clone());
        check.connect_toggled(move |c| {
            u.files.borrow_mut().picked[n] = c.is_active();
            update(&u, &total, &stash);
        });
        if item.kind == Kind::Game {
            games.append(&check);
        } else {
            list.append(&check);
        }
    }
    // Przewija się sama lista, żeby dysk na kopię był zawsze na widoku.
    let pages = gtk::Stack::builder().vexpand(true).vhomogeneous(false).build();
    let scroll = gtk::ScrolledWindow::builder().child(&card_files).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).min_content_height(120).overlay_scrolling(false).build();
    pages.add_named(&scroll, Some("0"));
    let games_shown = games.first_child().is_some();
    if games_shown {
        let count = scan.items.iter().filter(|i| i.kind == Kind::Game).count().to_string();
        let (card_games, inside) = card(tr("Gry — domyślnie ich nie przenosimy"), "applications-games-symbolic", "purple");
        inside.add_css_class("c-pad");
        inside.set_spacing(4);
        inside.append(&games);
        let scroll = |child: &gtk::Box| gtk::ScrolledWindow::builder().child(child).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).min_content_height(120).overlay_scrolling(false).build();
        pages.add_named(&scroll(&card_games), Some("1"));
        let tabs = Segmented::new(32, 13.0);
        let item = |label: String| Tab { label, tooltip: String::new() };
        let files = scan.items.iter().filter(|i| i.kind != Kind::Game && !migrate::kept_home(&disk, &i.partition)).count().to_string();
        tabs.set_items(vec![item(trf("Pliki ({count})", &[("count", &files)])), item(trf("Gry ({count})", &[("count", &count)]))], 0);
        tabs.set_focusable(true);
        tabs.set_halign(gtk::Align::Start);
        tabs.add_css_class("c-tabs");
        let stack = pages.clone();
        tabs.connect_picked(move |i| stack.set_visible_child_name(&i.to_string()));
        body.append(&tabs);
    }
    drop(state);
    if list.first_child().is_some() || games_shown {
        body.append(&pages);
    }
    body.append(&total);
    body.append(&stash);
    let again = gtk::Button::builder().label(tr("Szukaj ponownie")).css_classes(["c-button"]).halign(gtk::Align::Start).build();
    let u = ui.clone();
    again.connect_clicked(move |_| {
        rescan(&u);
        refresh_next(&u);
    });
    body.append(&again);
    update(ui, &total, &stash);
}

fn update(ui: &Rc<Ui>, total: &gtk::Label, holder: &gtk::Box) {
    while let Some(child) = holder.first_child() {
        holder.remove(&child);
    }
    set_error(ui, "");
    let disk = ui.cfg.borrow().disk.clone();
    let chosen = ui.files.borrow().selection(&disk);
    let Some(chosen) = chosen else {
        total.set_label(tr("Nic nie przenoszę."));
        return;
    };
    total.set_label(&trf("Razem do przeniesienia: {size}", &[("size", &size(chosen.megabytes()))]));
    let saved: u64 = chosen.stashed(&disk).map(|i| i.bytes).sum();
    if chosen.stashed(&disk).next().is_none() {
        return;
    }
    holder.append(&label(&trf("Część plików leży na dysku, który będzie skasowany ({size}). Podłącz dysk USB: najpierw skopiuję je tam i sprawdzę, dopiero potem wyczyszczę dysk. Kopia zostanie na USB.", &[("size", &bytes(saved))]), "c-badge-warn"));
    let Some(Ok(scan)) = ui.files.borrow().scan.clone() else { return };
    let found = targets(&scan, &chosen.items, &disk);
    if found.is_empty() {
        holder.append(&label(tr("Nie widzę dysku na kopię. Podłącz go i kliknij „Szukaj ponownie”."), "c-note"));
        return;
    }
    let names: Vec<String> = found
        .iter()
        .map(|t| format!("{}  •  {}  •  {}", t.partition, if t.label.is_empty() { &t.fs } else { &t.label }, trf("wolne {size}", &[("size", &size(t.free_mb))])))
        .collect();
    // Bez wcześniejszego wyboru: pierwszy dysk USB, na którym się zmieści. Wewnętrznego nie bierzemy sami.
    let current = ui.files.borrow().stash.clone();
    let selected = found
        .iter()
        .position(|t| Some(&t.partition) == current.as_ref())
        .or_else(|| found.iter().position(|t| t.usb && t.free_mb > saved >> 20));
    let mut items = vec![tr("— nie wybrano —")];
    items.extend(names.iter().map(String::as_str));
    let u = ui.clone();
    let paths: Vec<String> = found.iter().map(|t| t.partition.clone()).collect();
    ui.files.borrow_mut().stash = selected.map(|i| paths[i].clone());
    let drop = dropdown(&items, selected.map_or(0, |i| i as u32 + 1), move |i| {
        u.files.borrow_mut().stash = i.checked_sub(1).and_then(|i| paths.get(i)).cloned();
        set_error(&u, "");
    });
    holder.append(&field(tr("Dysk na kopię"), "drive-removable-media-symbolic", "orange", &drop));
}

/// „Dalej” na tym ekranie: zapisuje wybór albo mówi, czego brakuje.
pub fn apply_files(ui: &Ui) -> Result<(), String> {
    let disk = ui.cfg.borrow().disk.clone();
    let chosen = ui.files.borrow().selection(&disk);
    if let Some(t) = &chosen {
        t.validate(&disk)?;
        let need = estimate(&ui.catalog, &ui.cfg.borrow()).required_disk_mb(disk.swap_gb()) + t.megabytes();
        // Przy osobnej partycji domowej rozmiar dysku systemowego nic nie mówi.
        let separate = matches!(&disk, Disk::Manual { home: Some(_), .. });
        let have = ui.disk_size_mb.get();
        if !separate && have < need {
            return Err(trf("Pliki się nie zmieszczą: potrzeba około {need}, wybrane ma {have}. Odznacz część.", &[("need", &size(need)), ("have", &size(have))]));
        }
        let saved: u64 = t.stashed(&disk).map(|i| i.bytes).sum::<u64>() >> 20;
        if t.stash.as_ref().is_some_and(|s| saved > 0 && s.free_mb < saved + 256) {
            return Err(tr("Na dysku na kopię jest za mało miejsca.").into());
        }
    }
    ui.cfg.borrow_mut().transfer = chosen;
    Ok(())
}

/// Wraca do tego kroku, jeśli było w nim o co pytać.
pub fn back_to_files(ui: &Rc<Ui>) {
    let asked = ui.files.borrow().worth_asking();
    disk_step(ui, if asked { "files" } else { "where" });
}
