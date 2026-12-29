//! Przenoszenie plików ze starego systemu (Windows albo Linux): co znaleźć, czego nie ruszać i jak skopiować.
//! Tu nie ma montowania ani uprawnień root: wszystko działa na już zamontowanym katalogu.

use crate::config::{Disk, validate_device};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Desktop,
    Documents,
    Downloads,
    Pictures,
    Music,
    Videos,
    /// Pliki z konta Windows spoza powyższych folderów.
    Loose,
    /// Foldery i pliki leżące bezpośrednio na dysku (np. D:).
    Drive,
    Game,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Ścieżka względem partycji.
    pub from: String,
    /// Ścieżka w folderze docelowym; pusta = zawartość prosto do niego.
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub kind: Kind,
    /// Nazwa konta, dysku albo gry.
    pub name: String,
    /// Dodatkowy podfolder docelowy (launcher gry, nazwa dysku).
    pub sub: String,
    pub partition: String,
    pub disk: String,
    pub fs: String,
    pub paths: Vec<Entry>,
    /// Ścieżki względem partycji, których nie kopiujemy (gry wewnątrz innych folderów).
    pub exclude: Vec<String>,
    pub files: u64,
    pub bytes: u64,
    pub largest: u64,
    /// Pliki tylko w chmurze: nie ma ich na dysku, więc nie da się ich skopiować.
    pub cloud: u64,
}

/// Partycja, na której można na chwilę odłożyć kopię.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub partition: String,
    pub disk: String,
    pub fs: String,
    pub label: String,
    pub free_mb: u64,
    pub usb: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Scan {
    pub items: Vec<Item>,
    pub targets: Vec<Target>,
    /// Partycje zaszyfrowane BitLockerem: widać, że są, ale nie da się ich przeczytać.
    pub locked: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transfer {
    pub items: Vec<Item>,
    /// Gdzie odłożyć pliki, które leżą na kasowanym dysku.
    pub stash: Option<Target>,
}

/// Czy instalacja z takim podziałem dysku skasuje tę partycję.
pub fn destroyed(disk: &Disk, partition: &str, on_disk: &str) -> bool {
    match disk {
        Disk::Auto { device, .. } => on_disk == device,
        Disk::Manual { efi, format_efi, boot, root, home, .. } => {
            partition == boot
                || partition == root
                || (*format_efi && partition == efi)
                || home.as_ref().is_some_and(|h| h.format && partition == h.device)
        }
    }
}

/// Partycja, która zostaje jako domowa: jej pliki są już na miejscu.
pub fn kept_home(disk: &Disk, partition: &str) -> bool {
    matches!(disk, Disk::Manual { home: Some(h), .. } if !h.format && h.device == partition)
}

impl Transfer {
    pub fn megabytes(&self) -> u64 {
        self.items.iter().map(|i| i.bytes).sum::<u64>().div_ceil(1 << 20)
    }

    /// Ile trzeba odłożyć na bok przed kasowaniem.
    pub fn stashed<'a>(&'a self, disk: &'a Disk) -> impl Iterator<Item = &'a Item> {
        self.items.iter().filter(|i| destroyed(disk, &i.partition, &i.disk))
    }

    pub fn validate(&self, disk: &Disk) -> Result<(), String> {
        for item in &self.items {
            validate_device(&item.partition)?;
            validate_device(&item.disk)?;
            validate_fs(&item.fs)?;
            let inside = item.paths.iter().map(|e| &e.from).chain(&item.exclude).all(|p| relative(p) && !p.is_empty());
            let outside = item.paths.iter().map(|e| &e.to).chain([&item.sub]).all(|p| relative(p));
            if !inside || !outside {
                return Err("Niepoprawna ścieżka na liście plików.".into());
            }
            if kept_home(disk, &item.partition) {
                return Err("Pliki z partycji domowej już na niej są, nie trzeba ich przenosić.".into());
            }
        }
        if self.stashed(disk).next().is_none() {
            return Ok(());
        }
        let Some(stash) = &self.stash else {
            return Err("Wybrane pliki leżą na kasowanym dysku. Podłącz dysk USB na kopię albo je odznacz.".into());
        };
        validate_device(&stash.partition)?;
        validate_device(&stash.disk)?;
        validate_fs(&stash.fs)?;
        let used = match disk {
            Disk::Auto { .. } => false,
            Disk::Manual { efi, boot, root, home, .. } => [efi, boot, root].contains(&&stash.partition) || home.as_ref().is_some_and(|h| h.device == stash.partition),
        };
        if used || destroyed(disk, &stash.partition, &stash.disk) || self.items.iter().any(|i| i.partition == stash.partition) {
            return Err("Kopia nie może trafić na dysk, który jest kasowany albo z którego przenosimy pliki.".into());
        }
        if stash.fs == "vfat" && self.stashed(disk).any(|i| i.largest >= u64::from(u32::MAX)) {
            return Err("Dysk USB ma format FAT32, a są pliki większe niż 4 GB. Użyj dysku exFAT albo NTFS.".into());
        }
        Ok(())
    }
}

fn validate_fs(fs: &str) -> Result<(), String> {
    if ["ntfs", "exfat", "vfat", "ext4", "btrfs", "xfs"].contains(&fs) { Ok(()) } else { Err(format!("Nieobsługiwany system plików: {fs}")) }
}

/// Bez `..` i bez ścieżek od korzenia.
fn relative(p: &str) -> bool {
    Path::new(p).components().all(|c| matches!(c, Component::Normal(_)))
}

// ---------------------------------------------------------------------------------------------
// Szukanie
// ---------------------------------------------------------------------------------------------

/// Zamontowana partycja do przejrzenia.
pub struct Volume {
    pub root: PathBuf,
    pub partition: String,
    pub disk: String,
    pub fs: String,
    pub label: String,
}

const FOLDERS: [(Kind, &[&str]); 6] = [
    (Kind::Desktop, &["Desktop", "Pulpit"]),
    (Kind::Documents, &["Documents", "Dokumenty"]),
    (Kind::Downloads, &["Downloads", "Pobrane"]),
    (Kind::Pictures, &["Pictures", "Obrazy"]),
    (Kind::Music, &["Music", "Muzyka"]),
    (Kind::Videos, &["Videos", "Wideo"]),
];

const SKIP_PROFILES: &[&str] = &["all users", "default", "default user", "defaultuser0", "wdagutilityaccount"];

/// W katalogu konta: ustawienia i śmieci Windowsa.
const SKIP_PROFILE: &[&str] = &[
    "appdata", "application data", "cookies", "local settings", "nethood", "printhood", "recent", "sendto",
    "start menu", "templates", "microsoftedgebackups", "intelgraphicsprofiles", "contacts", "links", "searches",
    "favorites", "3d objects", "my documents",
];

/// Na samym dysku: system, programy i biblioteki gier.
const SKIP_ROOT: &[&str] = &[
    "windows", "windows.old", "program files", "program files (x86)", "programdata", "users", "documents and settings",
    "system volume information", "recovery", "perflogs", "msocache", "intel", "amd", "nvidia", "config.msi",
    "found.000", "boot", "efi", "bootmgr", "bootnxt", "pagefile.sys", "hiberfil.sys", "swapfile.sys", "bootsect.bak",
    "steamlibrary", "steam", "epic games", "gog games", "riot games", "xboxgames", "windowsapps", "wpsystem",
    "deliveryoptimization", "onedrivetemp",
];

fn skip_file(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == "desktop.ini" || n == "thumbs.db" || n.ends_with(".lnk") || n.starts_with("ntuser.") || n.starts_with("usrclass.") || n.starts_with("dumpstack")
}

/// Nazwy w Windowsie nie rozróżniają wielkości liter, a zamontowany NTFS rozróżnia.
fn child(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.symlink_metadata().is_ok() {
        return Some(exact);
    }
    names(dir).into_iter().find(|n| n.eq_ignore_ascii_case(name)).map(|n| dir.join(n))
}

fn dig(root: &Path, path: &str) -> Option<PathBuf> {
    path.split('/').try_fold(root.to_path_buf(), |dir, part| child(&dir, part))
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    v.sort();
    v
}

/// Prawdziwy katalog, nie dowiązanie (Windows ma ich pełno i prowadzą w kółko).
fn is_dir(p: &Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| m.is_dir())
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().into_owned()
}

#[derive(Default)]
struct Sum {
    files: u64,
    bytes: u64,
    largest: u64,
    cloud: u64,
}

fn measure(path: &Path, exclude: &BTreeSet<PathBuf>, sum: &mut Sum) {
    let Ok(meta) = path.symlink_metadata() else { return };
    if exclude.contains(path) {
        return;
    }
    if meta.is_symlink() {
        // Sterownik NTFS pokazuje pliki „tylko w chmurze” jako dziwne dowiązania.
        if fs::read_link(path).is_ok_and(|t| t.to_string_lossy().contains("unsupported reparse")) {
            sum.cloud += 1;
        }
    } else if meta.is_dir() {
        for name in names(path) {
            measure(&path.join(name), exclude, sum);
        }
    } else if meta.is_file() && !path.file_name().is_some_and(|n| skip_file(&n.to_string_lossy())) {
        sum.files += 1;
        sum.bytes += meta.len();
        sum.largest = sum.largest.max(meta.len());
    }
}

struct Game {
    name: String,
    launcher: &'static str,
    volume: usize,
    paths: Vec<Entry>,
}

/// Wartość z pliku Steama: `"klucz"  "wartość"`.
fn vdf(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let mut parts = l.split('"').skip(1).step_by(2);
        (parts.next()?.eq_ignore_ascii_case(key)).then(|| parts.next().map(str::to_string)).flatten()
    })
}

/// System plików, na którym leży Linux (albo dane z Linuksa).
pub fn linux_fs(fs: &str) -> bool {
    ["ext4", "btrfs", "xfs"].contains(&fs)
}

/// Gdzie mogą leżeć katalogi domowe: zwykły układ, subwolumeny btrfs i systemy atomic.
fn home_roots(root: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = ["home", "@home", "var/home", "@/home", "root/home", "@rootfs/home"].iter().filter_map(|p| dig(root, p)).collect();
    for base in ["ostree/deploy", "root/ostree/deploy"].iter().filter_map(|p| dig(root, p)) {
        found.extend(names(&base).into_iter().map(|n| base.join(n).join("var/home")));
    }
    found.retain(|p| is_dir(p));
    found
}

/// Ma w środku to, co zostawia pierwsze logowanie.
fn looks_like_home(dir: &Path) -> bool {
    [".config", ".local", ".bashrc", ".profile", ".zshrc"].iter().any(|f| dir.join(f).symlink_metadata().is_ok())
}

/// Katalogi domowe na partycji Linuksa, z nazwą konta.
fn linux_homes(root: &Path) -> Vec<(String, PathBuf)> {
    let mut roots = home_roots(root);
    // Partycja, która sama jest „/home”: konta leżą prosto na niej.
    let top = roots.is_empty();
    if top {
        roots.push(root.to_path_buf());
    }
    roots
        .iter()
        .flat_map(|r| names(r).into_iter().map(move |n| (n.clone(), r.join(n))))
        .filter(|(n, p)| !n.starts_with(['.', '@']) && n != "lost+found" && is_dir(p) && (!top || looks_like_home(p)))
        .collect()
}

/// Narzędzia Steama, które udają gry.
fn steam_tool(name: &str) -> bool {
    ["Proton", "Steam Linux Runtime", "Steamworks"].iter().any(|p| name.starts_with(p))
}

/// Gry spoza Steama w `~/Games` (Lutris, Heroic).
fn home_games(volume: usize, root: &Path) -> Vec<Game> {
    let mut out = Vec::new();
    for (_, home) in linux_homes(root) {
        let mut dirs = vec![home.join("Games")];
        dirs.push(home.join("Games/Heroic"));
        for dir in dirs {
            for name in names(&dir) {
                let game = dir.join(&name);
                if is_dir(&game) && name != "Heroic" && name != "Prefixes" {
                    out.push(Game { name: name.clone(), launcher: "Linux", volume, paths: vec![Entry { from: rel(root, &game), to: name }] });
                }
            }
        }
    }
    out
}

fn steam_games(volume: usize, root: &Path) -> Vec<Game> {
    let mut libraries: Vec<PathBuf> = ["Program Files (x86)/Steam", "Program Files/Steam"].iter().filter_map(|p| dig(root, p)).collect();
    for top in names(root) {
        let dir = root.join(&top);
        if is_dir(&dir) {
            libraries.push(dir.clone());
            libraries.extend(names(&dir).into_iter().map(|n| dir.join(n)).filter(|p| is_dir(p)));
        }
    }
    for (_, home) in linux_homes(root) {
        const PLACES: [&str; 4] = [
            ".local/share/Steam",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
            ".var/app/com.valvesoftware.Steam/data/Steam",
            "snap/steam/common/.local/share/Steam",
        ];
        libraries.extend(PLACES.iter().map(|p| home.join(p)).filter(|p| is_dir(p)));
    }
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for apps in libraries.iter().filter_map(|l| child(l, "steamapps")) {
        if !seen.insert(apps.clone()) {
            continue;
        }
        for file in names(&apps).into_iter().filter(|n| n.starts_with("appmanifest_") && n.ends_with(".acf")) {
            let text = fs::read_to_string(apps.join(&file)).unwrap_or_default();
            let (Some(name), Some(dir)) = (vdf(&text, "name"), vdf(&text, "installdir")) else { continue };
            // „installdir” to sama nazwa folderu; cokolwiek innego to uszkodzony wpis.
            if dir.contains(['/', '\\']) || !relative(&dir) || dir.is_empty() || steam_tool(&name) {
                continue;
            }
            let Some(game) = child(&apps, "common").and_then(|c| child(&c, &dir)).filter(|p| is_dir(p)) else { continue };
            out.push(Game {
                name,
                launcher: "Steam",
                volume,
                paths: vec![
                    Entry { from: rel(root, &game), to: format!("steamapps/common/{dir}") },
                    Entry { from: rel(root, &apps.join(&file)), to: format!("steamapps/{file}") },
                ],
            });
        }
    }
    out
}

/// Epic pisze w manifestach ścieżki typu `D:\Gry\Nazwa`. Litery dysku tu nie znamy, więc szukamy
/// takiego folderu na każdej partycji.
fn epic_games(volumes: &[Volume]) -> Vec<Game> {
    let mut out = Vec::new();
    for v in volumes {
        let Some(dir) = dig(&v.root, "ProgramData/Epic/EpicGamesLauncher/Data/Manifests") else { continue };
        for file in names(&dir).into_iter().filter(|n| n.ends_with(".item")) {
            let text = fs::read_to_string(dir.join(file)).unwrap_or_default();
            let json: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            let (Some(name), Some(location)) = (json["DisplayName"].as_str(), json["InstallLocation"].as_str()) else { continue };
            let location = location.replace('\\', "/");
            let Some((_, path)) = location.split_once(":/") else { continue };
            let path = path.trim_matches('/');
            if path.is_empty() || !relative(path) {
                continue;
            }
            let found = volumes.iter().enumerate().find_map(|(i, w)| dig(&w.root, path).filter(|p| is_dir(p)).map(|p| (i, p)));
            let Some((volume, game)) = found else { continue };
            let folder = game.file_name().unwrap_or_default().to_string_lossy().into_owned();
            out.push(Game { name: name.into(), launcher: "Epic", volume, paths: vec![Entry { from: rel(&volumes[volume].root, &game), to: folder }] });
        }
    }
    out
}

/// Pozostałe launchery: jeden folder to jedna gra.
fn folder_games(volume: usize, root: &Path) -> Vec<Game> {
    const PLACES: [(&str, &str); 9] = [
        ("GOG", "GOG Games"),
        ("GOG", "Program Files (x86)/GOG Galaxy/Games"),
        ("Riot", "Riot Games"),
        ("Ubisoft", "Program Files (x86)/Ubisoft/Ubisoft Game Launcher/games"),
        ("EA", "Program Files/EA Games"),
        ("EA", "Program Files (x86)/Origin Games"),
        ("Xbox", "XboxGames"),
        ("Epic", "Program Files/Epic Games"),
        ("Epic", "Epic Games"),
    ];
    let mut out = Vec::new();
    for (launcher, place) in PLACES {
        let Some(dir) = dig(root, place) else { continue };
        for name in names(&dir) {
            let game = dir.join(&name);
            // „Riot Client” i „Launcher” to nie gry.
            if !is_dir(&game) || ["launcher", "riot client", "directxredist"].contains(&name.to_ascii_lowercase().as_str()) {
                continue;
            }
            out.push(Game { name: name.clone(), launcher, volume, paths: vec![Entry { from: rel(root, &game), to: name }] });
        }
    }
    out
}

fn item(v: &Volume, kind: Kind, name: &str, sub: &str, paths: Vec<Entry>, exclude: &BTreeSet<PathBuf>) -> Option<Item> {
    let mut sum = Sum::default();
    let none = BTreeSet::new();
    // Wykluczenia nie dotyczą samej gry, tylko folderów, w których akurat leży.
    let skip = if kind == Kind::Game { &none } else { exclude };
    for e in &paths {
        measure(&v.root.join(&e.from), skip, &mut sum);
    }
    if sum.files == 0 && sum.cloud == 0 {
        return None;
    }
    let inside = |p: &&PathBuf| paths.iter().any(|e| p.starts_with(v.root.join(&e.from)));
    Some(Item {
        kind,
        name: name.into(),
        sub: sub.into(),
        partition: v.partition.clone(),
        disk: v.disk.clone(),
        fs: v.fs.clone(),
        exclude: skip.iter().filter(inside).map(|p| rel(&v.root, p)).collect(),
        paths,
        files: sum.files,
        bytes: sum.bytes,
        largest: sum.largest,
        cloud: sum.cloud,
    })
}

fn known(name: &str, folders: &[(usize, String)]) -> Option<usize> {
    folders.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(i, _)| *i)
}

fn default_folders() -> Vec<(usize, String)> {
    FOLDERS.iter().enumerate().flat_map(|(i, (_, names))| names.iter().map(move |n| (i, n.to_string()))).collect()
}

/// Linux sam zapisuje, które foldery to Dokumenty, Pobrane itd. (w dowolnym języku).
fn linux_folders(home: &Path) -> Vec<(usize, String)> {
    const KEYS: [&str; 6] = ["DESKTOP", "DOCUMENTS", "DOWNLOAD", "PICTURES", "MUSIC", "VIDEOS"];
    let text = fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    let mut found: Vec<(usize, String)> = text
        .lines()
        .filter_map(|l| {
            let (key, value) = l.trim().strip_prefix("XDG_")?.split_once("_DIR=")?;
            let name = value.trim_matches('"').strip_prefix("$HOME/")?.trim_end_matches('/');
            (!name.is_empty() && !name.contains('/')).then(|| (KEYS.iter().position(|k| *k == key), name.to_string()))
        })
        .filter_map(|(i, n)| Some((i?, n)))
        .collect();
    found.extend(default_folders());
    found
}

/// Pozycje jednego konta: sześć znanych folderów i reszta jako „luźne”.
fn home_items(v: &Volume, user: &str, folders: [Vec<Entry>; 6], loose: Vec<Entry>, exclude: &BTreeSet<PathBuf>) -> Vec<Item> {
    let mut out = Vec::new();
    for ((kind, _), paths) in FOLDERS.iter().zip(folders) {
        out.extend(item(v, *kind, user, "", paths, exclude));
    }
    out.extend(item(v, Kind::Loose, user, "", loose, exclude));
    out
}

fn hidden_or_link(path: &Path, name: &str) -> bool {
    name.starts_with('.') || skip_file(name) || path.symlink_metadata().is_ok_and(|m| m.is_symlink())
}

fn windows_items(v: &Volume, exclude: &BTreeSet<PathBuf>) -> Vec<Item> {
    let mut out = Vec::new();
    let Some(users) = child(&v.root, "Users").filter(|p| is_dir(p)) else { return out };
    let names_of_folders = default_folders();
    for user in names(&users) {
        let home = users.join(&user);
        if !is_dir(&home) || SKIP_PROFILES.contains(&user.to_ascii_lowercase().as_str()) {
            continue;
        }
        let mut loose = Vec::new();
        // Foldery mogą leżeć w koncie albo, po włączeniu kopii OneDrive, w folderze OneDrive.
        let mut folders: [Vec<Entry>; 6] = Default::default();
        for name in names(&home) {
            let path = home.join(&name);
            let lower = name.to_ascii_lowercase();
            if hidden_or_link(&path, &name) || SKIP_PROFILE.contains(&lower.as_str()) {
                continue;
            }
            if let Some(i) = known(&name, &names_of_folders).filter(|_| is_dir(&path)) {
                folders[i].push(Entry { from: rel(&v.root, &path), to: String::new() });
            } else if lower.starts_with("onedrive") && is_dir(&path) {
                for inner in names(&path) {
                    let sub = path.join(&inner);
                    match known(&inner, &names_of_folders).filter(|_| is_dir(&sub)) {
                        Some(i) => folders[i].push(Entry { from: rel(&v.root, &sub), to: String::new() }),
                        None => loose.push(Entry { from: rel(&v.root, &sub), to: format!("OneDrive/{inner}") }),
                    }
                }
            } else {
                loose.push(Entry { from: rel(&v.root, &path), to: name });
            }
        }
        out.extend(home_items(v, &user, folders, loose, exclude));
    }
    out
}

fn linux_items(v: &Volume, exclude: &BTreeSet<PathBuf>) -> Vec<Item> {
    let mut out = Vec::new();
    for (user, home) in linux_homes(&v.root) {
        let names_of_folders = linux_folders(&home);
        let mut folders: [Vec<Entry>; 6] = Default::default();
        let mut loose = Vec::new();
        for name in names(&home) {
            let path = home.join(&name);
            // „snap” to dane programów, nie pliki użytkownika.
            if hidden_or_link(&path, &name) || name == "snap" {
                continue;
            }
            match known(&name, &names_of_folders).filter(|_| is_dir(&path)) {
                Some(i) => folders[i].push(Entry { from: rel(&v.root, &path), to: String::new() }),
                None => loose.push(Entry { from: rel(&v.root, &path), to: name }),
            }
        }
        out.extend(home_items(v, &user, folders, loose, exclude));
    }
    out
}

/// Dysk Linuksa bez systemu i bez kont: zwykłe dane. Rozruchowe i systemowe partycje odpadają.
fn linux_data(root: &Path) -> bool {
    const SYSTEM: [&str; 10] = ["etc", "usr", "var", "boot", "ostree", "@", "root", "grub", "grub2", "loader"];
    linux_homes(root).is_empty() && home_roots(root).is_empty() && !names(root).iter().any(|n| SYSTEM.contains(&n.as_str()) || n.starts_with("vmlinuz"))
}

fn drive_item(v: &Volume, exclude: &BTreeSet<PathBuf>) -> Option<Item> {
    let paths = names(&v.root)
        .into_iter()
        .filter(|n| {
            let lower = n.to_ascii_lowercase();
            !n.starts_with(['$', '.']) && !["lost+found", "timeshift"].contains(&lower.as_str()) && !SKIP_ROOT.contains(&lower.as_str()) && !skip_file(n) && !v.root.join(n).symlink_metadata().is_ok_and(|m| m.is_symlink())
        })
        .filter(|n| child(&v.root.join(n), "steamapps").is_none())
        .map(|n| Entry { from: n.clone(), to: n })
        .collect();
    let label: String = v.label.chars().filter(|c| !c.is_control() && *c != '/').collect();
    let label = if label.trim_matches(['.', ' ']).is_empty() { v.partition.trim_start_matches("/dev/").to_string() } else { label };
    item(v, Kind::Drive, &label, &label, paths, exclude)
}

/// Przegląda zamontowane partycje i zwraca to, co da się przenieść.
pub fn scan(volumes: &[Volume]) -> Vec<Item> {
    let mut games = epic_games(volumes);
    for (i, v) in volumes.iter().enumerate() {
        games.extend(steam_games(i, &v.root));
        games.extend(folder_games(i, &v.root));
        games.extend(home_games(i, &v.root));
    }
    let mut taken = BTreeSet::new();
    // Epic jest pierwszy, więc ta sama gra znaleziona po folderze nie wejdzie drugi raz.
    games.retain(|g| taken.insert((g.volume, g.paths[0].from.to_lowercase())));
    let mut out = Vec::new();
    for (i, v) in volumes.iter().enumerate() {
        let exclude: BTreeSet<PathBuf> = games.iter().filter(|g| g.volume == i).flat_map(|g| g.paths.iter().map(|e| v.root.join(&e.from))).collect();
        if linux_fs(&v.fs) {
            out.extend(linux_items(v, &exclude));
            if linux_data(&v.root) {
                out.extend(drive_item(v, &exclude));
            }
        } else {
            out.extend(windows_items(v, &exclude));
            out.extend(drive_item(v, &exclude));
        }
    }
    for g in games {
        let v = &volumes[g.volume];
        out.extend(item(v, Kind::Game, &g.name, g.launcher, g.paths, &BTreeSet::new()));
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Kopiowanie
// ---------------------------------------------------------------------------------------------

/// Nazwa folderu w katalogu domowym w języku systemu.
pub fn folder(kind: Kind, locale: &str) -> &'static str {
    let lang = ["pl", "de", "uk"].iter().position(|l| locale.starts_with(l)).unwrap_or(3);
    let names = match kind {
        Kind::Desktop => ["Pulpit", "Schreibtisch", "Стільниця", "Desktop"],
        Kind::Documents => ["Dokumenty", "Dokumente", "Документи", "Documents"],
        Kind::Downloads => ["Pobrane", "Downloads", "Завантаження", "Downloads"],
        Kind::Pictures => ["Obrazy", "Bilder", "Зображення", "Pictures"],
        Kind::Music => ["Muzyka", "Musik", "Музика", "Music"],
        Kind::Videos => ["Wideo", "Videos", "Відео", "Videos"],
        Kind::Loose => ["Inne pliki", "Weitere Dateien", "Інші файли", "Other files"],
        Kind::Drive => ["Z innych dysków", "Von anderen Laufwerken", "З інших дисків", "From other drives"],
        Kind::Game => ["Stare gry", "Alte Spiele", "Старі ігри", "Old games"],
    };
    names[lang]
}

/// Zawartość `~/.config/user-dirs.dirs`, żeby system wiedział, że to są te foldery.
pub fn user_dirs(locale: &str) -> String {
    [("DESKTOP", Kind::Desktop), ("DOCUMENTS", Kind::Documents), ("DOWNLOAD", Kind::Downloads), ("PICTURES", Kind::Pictures), ("MUSIC", Kind::Music), ("VIDEOS", Kind::Videos)]
        .iter()
        .map(|(key, kind)| format!("XDG_{key}_DIR=\"$HOME/{}\"\n", folder(*kind, locale)))
        .collect()
}

/// Co się udało, a co nie.
#[derive(Default)]
pub struct Report {
    /// Pary (źródło, kopia), do sprawdzenia.
    pub copied: Vec<(PathBuf, PathBuf)>,
    pub failed: Vec<String>,
}

fn same(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (fs::File::open(a)?, fs::File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut x, mut y) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            return Ok(true);
        }
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

/// „raport.pdf” → „raport (2).pdf”.
fn numbered(path: &Path, n: u32) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    path.with_file_name(format!("{stem} ({n}){ext}"))
}

fn copy_file(src: &Path, dst: &Path, keep_mode: bool, done: &mut dyn FnMut(u64)) -> io::Result<PathBuf> {
    // Nigdy nie nadpisujemy: ten sam plik pomijamy, inny dostaje numer.
    let mut to = dst.to_path_buf();
    let mut n = 2;
    while to.symlink_metadata().is_ok() {
        if to.is_file() && same(src, &to)? {
            done(to.metadata()?.len());
            return Ok(to);
        }
        to = numbered(dst, n);
        n += 1;
    }
    let mut from = fs::File::open(src)?;
    let modified = from.metadata()?.modified().ok();
    let mut out = fs::OpenOptions::new().write(true).create_new(true).open(&to)?;
    let mut buf = vec![0; 1 << 20];
    let result = (|| loop {
        let len = from.read(&mut buf)?;
        if len == 0 {
            return Ok(());
        }
        out.write_all(&buf[..len])?;
        done(len as u64);
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&to);
        return Err(e);
    }
    if keep_mode {
        // Skrypty i programy z Linuksa mają się dalej uruchamiać. Z NTFS wszystko wygląda na
        // wykonywalne, więc tam tego nie przenosimy.
        let _ = from.metadata().and_then(|m| out.set_permissions(m.permissions()));
    }
    if let Some(time) = modified {
        // Daty zdjęć i dokumentów mają zostać; brak tej możliwości to nie błąd.
        let _ = out.set_modified(time);
    }
    Ok(to)
}

/// Kopiuje plik albo katalog. Dowiązania i pliki specjalne pomija; błędy zbiera i idzie dalej.
pub fn copy_tree(src: &Path, dst: &Path, exclude: &BTreeSet<PathBuf>, keep_mode: bool, done: &mut dyn FnMut(u64), report: &mut Report) {
    if exclude.contains(src) {
        return;
    }
    let meta = match src.symlink_metadata() {
        Ok(m) => m,
        Err(e) => return report.failed.push(format!("{}: {e}", src.display())),
    };
    if meta.is_dir() {
        if let Err(e) = fs::create_dir_all(dst) {
            return report.failed.push(format!("{}: {e}", dst.display()));
        }
        match fs::read_dir(src) {
            Ok(entries) => {
                for entry in entries {
                    match entry {
                        Ok(e) => copy_tree(&e.path(), &dst.join(e.file_name()), exclude, keep_mode, done, report),
                        Err(e) => report.failed.push(format!("{}: {e}", src.display())),
                    }
                }
            }
            Err(e) => report.failed.push(format!("{}: {e}", src.display())),
        }
    } else if meta.is_file() && !src.file_name().is_some_and(|n| skip_file(&n.to_string_lossy())) {
        let parent = dst.parent().map_or(Ok(()), fs::create_dir_all);
        match parent.and_then(|()| copy_file(src, dst, keep_mode, done)) {
            Ok(to) => report.copied.push((src.to_path_buf(), to)),
            Err(e) => report.failed.push(format!("{}: {e}", src.display())),
        }
    }
}

/// Kopiuje jedną pozycję z zamontowanej partycji `volume` do katalogu `into`.
pub fn copy_item(item: &Item, volume: &Path, into: &Path, done: &mut dyn FnMut(u64), report: &mut Report) {
    let exclude = item.exclude.iter().map(|p| volume.join(p)).collect();
    for e in &item.paths {
        let dst = if e.to.is_empty() { into.to_path_buf() } else { into.join(&e.to) };
        copy_tree(&volume.join(&e.from), &dst, &exclude, linux_fs(&item.fs), done, report);
    }
}

/// Porównuje kopie z oryginałami bajt po bajcie.
pub fn verify(report: &Report, done: &mut dyn FnMut(u64)) -> Vec<String> {
    let mut bad = Vec::new();
    for (src, dst) in &report.copied {
        match same(src, dst) {
            Ok(true) => {}
            Ok(false) => bad.push(format!("{}: kopia różni się od oryginału", src.display())),
            Err(e) => bad.push(format!("{}: {e}", src.display())),
        }
        done(src.metadata().map_or(0, |m| m.len()));
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Tmp {
            let p = std::env::temp_dir().join(format!("crystalos-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
        fn file(&self, path: &str, content: &str) {
            let p = self.0.join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, content).unwrap();
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn windows(name: &str) -> (Tmp, Vec<Item>) {
        let t = Tmp::new(name);
        t.file("Windows/System32/kernel.dll", "x");
        t.file("Program Files/App/app.exe", "x");
        t.file("pagefile.sys", "x");
        t.file("Projekty/plan.txt", "plan");
        t.file("Users/Ola/Documents/list.txt", "list");
        t.file("Users/Ola/Documents/desktop.ini", "x");
        t.file("Users/Ola/OneDrive/Pulpit/notatka.txt", "n");
        t.file("Users/Ola/notes.md", "m");
        t.file("Users/Ola/AppData/Local/cache.bin", "x");
        t.file("Users/Default/Documents/x.txt", "x");
        t.file("Program Files (x86)/Steam/steamapps/appmanifest_10.acf", "\"AppState\"\n{\n\t\"name\"\t\t\"Portal\"\n\t\"installdir\"\t\t\"Portal\"\n}\n");
        t.file("Program Files (x86)/Steam/steamapps/common/Portal/portal.exe", "game");
        t.file("ProgramData/Epic/EpicGamesLauncher/Data/Manifests/a.item", r#"{"DisplayName":"Fort","InstallLocation":"C:\\Gry\\Fort"}"#);
        t.file("Gry/Fort/fort.exe", "game");
        t.file("Gry/save.txt", "s");
        let items = scan(&[Volume { root: t.0.clone(), partition: "/dev/sda3".into(), disk: "/dev/sda".into(), fs: "ntfs".into(), label: "Win".into() }]);
        (t, items)
    }

    #[test]
    fn finds_user_files_and_games_but_no_system() {
        let (_t, items) = windows("scan");
        let get = |kind| items.iter().filter(move |i| i.kind == kind);
        assert_eq!(get(Kind::Documents).map(|i| i.files).sum::<u64>(), 1);
        assert_eq!(get(Kind::Desktop).next().unwrap().paths[0].from, "Users/Ola/OneDrive/Pulpit");
        assert_eq!(get(Kind::Loose).next().unwrap().paths, [Entry { from: "Users/Ola/notes.md".into(), to: "notes.md".into() }]);
        let drive = get(Kind::Drive).next().unwrap();
        assert_eq!(drive.paths.iter().map(|e| e.from.as_str()).collect::<Vec<_>>(), ["Gry", "Projekty"]);
        assert_eq!(drive.exclude, ["Gry/Fort"]);
        assert_eq!(drive.files, 2);
        let mut games: Vec<_> = get(Kind::Game).map(|i| (i.name.as_str(), i.sub.as_str())).collect();
        games.sort();
        assert_eq!(games, [("Fort", "Epic"), ("Portal", "Steam")]);
        assert!(items.iter().all(|i| i.name != "Default"));
    }

    #[test]
    fn copies_without_overwriting_and_skips_games() {
        let (t, items) = windows("copy");
        let out = Tmp::new("copy-out");
        out.file("plan.txt", "coś innego");
        let drive = items.iter().find(|i| i.kind == Kind::Drive).unwrap();
        out.file("Projekty/plan.txt", "coś innego");
        let mut report = Report::default();
        let mut bytes = 0;
        copy_item(drive, &t.0, &out.0, &mut |n| bytes += n, &mut report);
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert_eq!(fs::read_to_string(out.0.join("Projekty/plan.txt")).unwrap(), "coś innego");
        assert_eq!(fs::read_to_string(out.0.join("Projekty/plan (2).txt")).unwrap(), "plan");
        assert!(!out.0.join("Gry/Fort").exists());
        assert_eq!(bytes, drive.bytes);
        assert!(verify(&report, &mut |_| {}).is_empty());
        fs::write(out.0.join("Gry/save.txt"), "Z").unwrap();
        assert_eq!(verify(&report, &mut |_| {}).len(), 1);
    }

    #[test]
    fn finds_linux_homes_in_any_layout() {
        let t = Tmp::new("linux");
        t.file("etc/fstab", "x");
        t.file("@home/jan/.config/user-dirs.dirs", "XDG_DOCUMENTS_DIR=\"$HOME/Papiery\"\n");
        t.file("@home/jan/Papiery/a.txt", "a");
        t.file("@home/jan/Downloads/b.iso", "b");
        t.file("@home/jan/projekt/run.sh", "c");
        t.file("@home/jan/.ssh/id", "klucz");
        t.file("@home/jan/snap/x", "x");
        t.file("@home/jan/Games/Heroic/Hades/h.bin", "g");
        t.file("@home/jan/.local/share/Steam/steamapps/appmanifest_1.acf", "\"name\" \"Proton 9\"\n\"installdir\" \"Proton\"\n");
        t.file("@home/jan/.local/share/Steam/steamapps/common/Proton/p", "p");
        let items = scan(&[Volume { root: t.0.clone(), partition: "/dev/sdb2".into(), disk: "/dev/sdb".into(), fs: "btrfs".into(), label: String::new() }]);
        let mut found: Vec<_> = items.iter().map(|i| (format!("{:?}", i.kind), i.files)).collect();
        found.sort();
        let want = [("Documents", 1), ("Downloads", 1), ("Game", 1), ("Loose", 1)];
        assert_eq!(found, want.map(|(k, n)| (k.to_string(), n)));
    }

    #[test]
    fn a_boot_partition_is_not_mistaken_for_data() {
        let t = Tmp::new("boot");
        t.file("vmlinuz-6.1", "x");
        t.file("grub2/grub.cfg", "x");
        let volume = |root: &Path| Volume { root: root.to_path_buf(), partition: "/dev/sda2".into(), disk: "/dev/sda".into(), fs: "ext4".into(), label: String::new() };
        assert!(scan(&[volume(&t.0)]).is_empty());
        let data = Tmp::new("data");
        data.file("filmy/a.mkv", "x");
        assert_eq!(scan(&[volume(&data.0)])[0].kind, Kind::Drive);
    }

    #[test]
    fn refuses_to_lose_files_on_the_erased_disk() {
        let (_t, items) = windows("validate");
        let auto = Disk::Auto { device: "/dev/sda".into(), passphrase: None, swap_gb: 0 };
        let mut t = Transfer { items, stash: None };
        assert!(t.validate(&auto).unwrap_err().contains("USB"));
        assert!(t.validate(&Disk::Auto { device: "/dev/sdb".into(), passphrase: None, swap_gb: 0 }).is_ok());
        let usb = |partition: &str, disk: &str| Target { partition: partition.into(), disk: disk.into(), fs: "exfat".into(), label: String::new(), free_mb: 1000, usb: true };
        t.stash = Some(usb("/dev/sda4", "/dev/sda"));
        assert!(t.validate(&auto).is_err());
        t.stash = Some(usb("/dev/sdb1", "/dev/sdb"));
        assert!(t.validate(&auto).is_ok());
        t.items[0].paths[0].from = "../etc".into();
        assert!(t.validate(&auto).is_err());
    }
}
