//! Odczyt stanu systemu i sprzętu. Bez GTK i bez uprawnień roota, żeby dało się testować.

use serde::Deserialize;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

#[derive(Clone)]
pub struct Snapshot {
    /// „26.12.2026, 00:05”.
    pub date: String,
    /// Nazwa katalogu migawki, np. „2026-12-26_000500”.
    pub name: String,
    /// Katalog domowy tego użytkownika w migawce.
    pub home: PathBuf,
}

/// Migawki, w których jest katalog tego użytkownika, od najnowszej.
pub fn snapshots(root: &Path, home: &Path) -> Vec<Snapshot> {
    let Some(user) = home.file_name() else { return Vec::new() };
    let mut out: Vec<Snapshot> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let home = entry.path().join(user);
            (name.starts_with("20") && home.is_dir()).then(|| Snapshot { date: snapshot_date(&name), name, home })
        })
        .collect();
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

fn snapshot_date(name: &str) -> String {
    let parts = name.split_once('_').and_then(|(day, time)| {
        let (year, rest) = day.split_once('-')?;
        let (month, day) = rest.split_once('-')?;
        Some(format!("{day}.{month}.{year}, {}:{}", time.get(0..2)?, time.get(2..4)?))
    });
    parts.unwrap_or_else(|| name.to_string())
}

/// Kopiuje wybrane rzeczy z migawki do `into/<migawka>/…`, z tym samym układem folderów.
/// Nigdy nie nadpisuje: kolejna kopia dostaje numer. Zwraca folder z kopiami.
pub fn restore(snapshot: &Snapshot, chosen: &[PathBuf], into: &Path) -> Result<PathBuf, String> {
    let folder = into.join(&snapshot.name);
    for source in chosen {
        let relative = source
            .strip_prefix(&snapshot.home)
            .ok()
            .filter(|r| !r.as_os_str().is_empty() && r.components().all(|c| matches!(c, Component::Normal(_))))
            .ok_or_else(|| "Wybierz pliki lub foldery z wnętrza tej migawki.".to_string())?;
        let mut target = folder.join(relative);
        let name = target.file_name().unwrap_or_default().to_os_string();
        let mut n = 1;
        while target.symlink_metadata().is_ok() {
            n += 1;
            let mut numbered = name.clone();
            numbered.push(format!(" ({n})"));
            target.set_file_name(numbered);
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let out = Command::new("cp")
            .args(["-a", "--reflink=auto", "--"])
            .args([source, &target])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
    }
    Ok(folder)
}

#[derive(Debug, Default, Deserialize)]
pub struct Status {
    #[serde(default)]
    pub deployments: Vec<Deployment>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Deployment {
    #[serde(default)]
    pub booted: bool,
    #[serde(default)]
    pub staged: bool,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub timestamp: u64,
    #[serde(default)]
    pub container_image_reference: String,
    #[serde(default)]
    pub container_image_reference_digest: String,
    #[serde(default)]
    pub requested_packages: Vec<String>,
    #[serde(default)]
    pub requested_local_packages: Vec<String>,
}

impl Deployment {
    /// Obraz w rejestrze, z którego przychodzą aktualizacje; `None` dla obrazu lokalnego.
    pub fn remote_image(&self) -> Option<&str> {
        ["docker://", "ostree-unverified-registry:"]
            .iter()
            .find_map(|mark| self.container_image_reference.split_once(mark))
            .map(|(_, image)| image)
    }

    /// Nazwa obrazu bez przedrostków transportu.
    pub fn image(&self) -> &str {
        let r = &self.container_image_reference;
        r.rsplit_once("docker://")
            .or_else(|| r.rsplit_once(':').filter(|_| !r.contains('/')))
            .map_or(r, |(_, image)| image)
    }
}

impl Status {
    pub fn parse(json: &str) -> Result<Status, String> {
        serde_json::from_str(json).map_err(|e| format!("nieczytelny stan systemu: {e}"))
    }

    pub fn read() -> Result<Status, String> {
        let out = std::process::Command::new("rpm-ostree")
            .args(["status", "--json"])
            .output()
            .map_err(|_| "Ten system nie obsługuje aktualizacji atomowych.".to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Status::parse(&String::from_utf8_lossy(&out.stdout))
    }

    pub fn booted(&self) -> Option<&Deployment> {
        self.deployments.iter().find(|d| d.booted)
    }

    /// Nowa wersja czekająca na restart.
    pub fn staged(&self) -> Option<&Deployment> {
        self.deployments.iter().find(|d| d.staged)
    }

    /// Pakiety doinstalowane do systemu (w tym czekające na restart).
    pub fn extra_packages(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self
            .deployments
            .first()
            .into_iter()
            .chain(self.booted())
            .flat_map(|d| {
                d.requested_packages
                    .iter()
                    .chain(&d.requested_local_packages)
            })
            .map(String::as_str)
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// Wersja, do której można wrócić.
    pub fn previous(&self) -> Option<&Deployment> {
        self.deployments.iter().find(|d| !d.booted && !d.staged)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SystemUpdate {
    #[default]
    Current,
    Available,
    /// Najnowsza wersja już raz nie wystartowała na tym komputerze.
    Skipped,
}

/// Ta sama reguła co w `/usr/libexec/crystalos/upgrade`.
pub fn compare(booted: &str, remote: &str, bad: &str) -> SystemUpdate {
    if booted == remote {
        SystemUpdate::Current
    } else if bad.lines().any(|l| l == remote) {
        SystemUpdate::Skipped
    } else {
        SystemUpdate::Available
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Check {
    pub system: SystemUpdate,
    /// Programy CrystalOS z wydania `programy` (nakładka systemd-sysext).
    pub crystal_apps: Vec<App>,
    /// Flatpaki, dla których czeka nowa wersja.
    pub apps: Vec<App>,
    /// AppImage z ~/Applications (sprawdza `lpm appimage check`).
    pub appimages: Vec<App>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct App {
    pub name: String,
    /// Rozmiar do pobrania tak, jak podaje go flatpak; może być pusty.
    pub size: String,
    /// Która wersja czeka; może być pusta.
    pub version: String,
}

pub fn parse_apps(text: &str) -> Vec<App> {
    text.lines()
        .filter_map(|line| {
            let mut columns = line.split('\t');
            let name = columns.next()?.trim();
            let version = columns.next().unwrap_or_default().trim();
            (!name.is_empty()).then(|| App {
                name: name.to_string(),
                size: columns.next().unwrap_or_default().trim().to_string(),
                version: version.to_string(),
            })
        })
        .collect()
}

/// Odpowiedź `lpm appimage check --json`: tylko te, które mają nowszą wersję.
pub fn parse_appimages(json: &str) -> Vec<App> {
    let value: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    value["apps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["update"].as_bool() == Some(true))
        .map(|a| {
            let text = |key: &str| a[key].as_str().unwrap_or_default().to_string();
            let megabytes = a["size"].as_u64().unwrap_or(0).div_ceil(1_048_576);
            App {
                name: text("name"),
                size: if megabytes == 0 {
                    String::new()
                } else {
                    format!("{megabytes} MB")
                },
                version: text("available"),
            }
        })
        .collect()
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    // Limit czasu: bez sieci okno nie może sprawdzać w nieskończoność.
    let out = std::process::Command::new("timeout")
        .arg("40")
        .arg(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Czy obraz w rejestrze powstał przed uruchomionym (system z płyty, jeszcze nieopublikowany).
fn older_than(url: &str, booted_at: u64) -> bool {
    output("skopeo", &["inspect", "--format", "{{.Created}}", url])
        .and_then(|created| {
            let seconds = created.get(..19)?.to_string();
            output("date", &["-u", "-d", &seconds, "+%s"])?.parse::<u64>().ok()
        })
        .is_some_and(|created| created < booted_at)
}

/// Parsuje `manifest.txt` z wydania `programy` i zwraca programy, które mają nowszy commit
/// niż ten w obrazie (`/usr/share/crystalos/apps`) lub w aktywnej nakładce (`/var/lib/extensions`).
pub fn parse_crystal_apps(
    manifest: &str,
    image_time: u64,
    overlay_state: &str,
    base_commit: impl Fn(&str) -> Option<String>,
) -> Vec<App> {
    let mut manifest_time: Option<u64> = None;
    let mut wanted = Vec::new();
    for line in manifest.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("time") => {
                manifest_time = parts.next().and_then(|t| t.parse::<u64>().ok());
            }
            Some("app") => {
                let (Some(name), Some(commit)) = (parts.next(), parts.next()) else { continue };
                if manifest_time.is_some_and(|t| t <= image_time) {
                    return Vec::new();
                }
                let in_base = base_commit(name).is_some_and(|c| c.trim() == commit);
                let in_overlay = overlay_state
                    .lines()
                    .any(|l| {
                        let mut p = l.split_whitespace();
                        p.next() == Some(name) && p.next() == Some(commit)
                    });
                if !in_base && !in_overlay {
                    let short = commit.get(..7).unwrap_or(commit);
                    wanted.push(App {
                        name: name.to_string(),
                        version: String::new(),
                        size: short.to_string(),
                    });
                }
            }
            _ => {}
        }
    }
    wanted
}

fn check_crystal_apps() -> Vec<App> {
    let apps_dir = Path::new("/usr/share/crystalos/apps");
    let Ok(image_time) = std::fs::read_to_string(apps_dir.join(".time"))
        .map(|s| s.trim().parse::<u64>().unwrap_or(0))
    else {
        return Vec::new();
    };
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let manifest_url = format!(
        "https://github.com/laghert/CrystalOS/releases/download/programy/manifest.txt?t={ts}"
    );
    let Some(manifest) = output("curl", &["-fsSL", "--proto", "=https", &manifest_url]) else {
        return Vec::new();
    };
    let overlay_state =
        std::fs::read_to_string("/var/lib/extensions/crystalos-apps/state").unwrap_or_default();
    parse_crystal_apps(&manifest, image_time, &overlay_state, |name| {
        std::fs::read_to_string(apps_dir.join(name)).ok()
    })
}

/// Sprawdza bez uprawnień roota i bez pobierania. `None`: nie udało się (zwykle brak sieci).
pub fn check(booted: Option<&Deployment>, bad: &str) -> Option<Check> {
    let system = match booted.and_then(|d| Some((d, d.remote_image()?))) {
        Some((d, image)) => {
            let url = format!("docker://{image}");
            let remote = output("skopeo", &["inspect", "--format", "{{.Digest}}", &url])?;
            match compare(&d.container_image_reference_digest, &remote, bad) {
                SystemUpdate::Current => SystemUpdate::Current,
                _ if older_than(&url, d.timestamp) => SystemUpdate::Current,
                other => other,
            }
        }
        None => SystemUpdate::Current,
    };
    let crystal_apps = check_crystal_apps();
    let apps = output(
        "flatpak",
        &["remote-ls", "--updates", "--app", "--columns=name,version,download-size"],
    )?;
    Some(Check {
        system,
        crystal_apps,
        apps: parse_apps(&apps),
        // brak sieci dla AppImage nie może unieważnić reszty sprawdzenia
        appimages: output("lpm", &["appimage", "check", "--json"])
            .map(|json| parse_appimages(&json))
            .unwrap_or_default(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Graphics,
    Network,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Device {
    pub class: Class,
    pub vendor: u16,
    pub product: u16,
    pub driver: Option<String>,
}

impl Device {
    pub fn vendor_name(&self) -> String {
        match self.vendor {
            0x8086 => "Intel".into(),
            0x10de => "NVIDIA".into(),
            0x1002 => "AMD".into(),
            0x14e4 => "Broadcom".into(),
            0x10ec => "Realtek".into(),
            0x168c | 0x17cb => "Qualcomm Atheros".into(),
            0x14c3 => "MediaTek".into(),
            0x1af4 | 0x1b36 | 0x1234 => "Maszyna wirtualna".into(),
            v => format!("Producent {v:04x}"),
        }
    }

    /// Co użytkownik powinien wiedzieć o tym urządzeniu.
    pub fn advice(&self) -> Option<&'static str> {
        match (self.class, self.vendor, self.driver.as_deref()) {
            (Class::Graphics, 0x10de, Some("nouveau")) if self.product >= 0x1e00 => {
                Some("Działa otwarty sterownik. Do gier lepszy jest sterownik NVIDIA.")
            }
            (Class::Network, 0x14e4, None) => Some(
                "Ta karta Broadcom nie ma sterownika. Wyłącz Secure Boot w ustawieniach komputera albo użyj kabla lub adaptera USB.",
            ),
            (_, _, None) => Some("Brak sterownika: urządzenie nie będzie działać."),
            _ => None,
        }
    }
}

/// Karty graficzne i sieciowe z `/sys/bus/pci/devices`.
pub fn devices(pci: &Path) -> Vec<Device> {
    let hex = |path: &Path| {
        let text = std::fs::read_to_string(path).ok()?;
        u32::from_str_radix(text.trim().trim_start_matches("0x"), 16).ok()
    };
    let mut dirs: Vec<_> = std::fs::read_dir(pci)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    dirs.sort();
    dirs.iter()
        .filter_map(|dir| {
            let class = match hex(&dir.join("class"))? >> 16 {
                0x02 => Class::Network,
                0x03 => Class::Graphics,
                _ => return None,
            };
            Some(Device {
                class,
                vendor: hex(&dir.join("vendor"))? as u16,
                product: hex(&dir.join("device"))? as u16,
                driver: std::fs::read_link(dir.join("driver"))
                    .ok()
                    .and_then(|l| l.file_name().map(|n| n.to_string_lossy().into_owned())),
            })
        })
        .collect()
}

/// Odkłada ustawienia pulpitu do kopii i kładzie domyślne CrystalOS z `skel`. Zwraca ścieżkę
/// kopii albo `None`, gdy nie było czego ruszać.
pub fn reset_desktop(
    config: &Path,
    skel: &Path,
    stamp: u64,
) -> std::io::Result<Option<std::path::PathBuf>> {
    let current = config.join("crystalde");
    if !current.is_dir() {
        return Ok(None);
    }
    let backup = config.join(format!("crystalde.kopia-{stamp}"));
    std::fs::rename(&current, &backup)?;
    // Układ klawiatury zostaje: po resecie do „pl” np. niemieckiego hasła nie dałoby się wpisać.
    let keyboard = std::fs::read_to_string(backup.join("config.toml"))
        .unwrap_or_default()
        .lines()
        .find(|l| l.starts_with("xkb_layout"))
        .map(str::to_string);
    let mut defaults = std::fs::read_to_string(skel.join("config.toml")).unwrap_or_default();
    if let Some(line) = keyboard {
        if let Some(at) = defaults.find("[general]\n") {
            defaults.insert_str(at + "[general]\n".len(), &format!("{line}\n"));
        } else {
            defaults.push_str(&format!("[general]\n{line}\n"));
        }
    }
    if !defaults.is_empty() {
        std::fs::create_dir_all(&current)?;
        std::fs::write(current.join("config.toml"), defaults)?;
    }
    Ok(Some(backup))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str = r#"{"deployments":[
      {"staged":true,"booted":false,"version":"45.3","container-image-reference":"ostree-image-signed:docker://ghcr.io/laghert/crystalos:crystalde"},
      {"booted":true,"version":"45.2","timestamp":5,"container-image-reference":"ostree-unverified-registry:ghcr.io/laghert/crystalos:crystalde","extra":1},
      {"booted":false,"version":"45.1"}]}"#;

    #[test]
    fn deployments() {
        let s = Status::parse(STATUS).unwrap();
        assert_eq!(s.booted().unwrap().version, "45.2");
        assert_eq!(s.staged().unwrap().version, "45.3");
        assert_eq!(s.previous().unwrap().version, "45.1");
        assert_eq!(
            s.staged().unwrap().image(),
            "ghcr.io/laghert/crystalos:crystalde"
        );
        assert!(Status::parse("x").is_err());
        assert!(s.extra_packages().is_empty());
        let layered = Status::parse(
            r#"{"deployments":[{"requested-packages":["htop","vim"]},{"booted":true,"requested-packages":["htop"]}]}"#,
        )
        .unwrap();
        assert_eq!(layered.extra_packages(), ["htop", "vim"]);
    }

    #[test]
    fn system_update_follows_the_upgrade_script() {
        assert_eq!(compare("sha256:a", "sha256:a", ""), SystemUpdate::Current);
        assert_eq!(
            compare("sha256:a", "sha256:b", "sha256:c\n"),
            SystemUpdate::Available
        );
        assert_eq!(
            compare("sha256:a", "sha256:b", "sha256:b\n"),
            SystemUpdate::Skipped
        );
        let s = Status::parse(STATUS).unwrap();
        assert_eq!(
            s.booted().unwrap().remote_image(),
            Some("ghcr.io/laghert/crystalos:crystalde")
        );
        assert_eq!(Deployment::default().remote_image(), None);
    }

    #[test]
    fn app_updates_have_names_and_sizes() {
        let apps = parse_apps("Discord\t1.2\t57,1 MB\n\nGIMP\n");
        assert_eq!(apps.len(), 2);
        assert_eq!((apps[0].name.as_str(), apps[0].size.as_str()), ("Discord", "57,1 MB"));
        assert_eq!(apps[0].version, "1.2");
        assert_eq!(apps[1].size, "");
        let images = parse_appimages(
            r#"{"apps":[{"name":"rpcs3","update":true,"size":2097152,"available":"v2"},{"name":"x","update":false}]}"#,
        );
        assert_eq!(images.len(), 1);
        assert_eq!((images[0].size.as_str(), images[0].version.as_str()), ("2 MB", "v2"));
    }

    #[test]
    fn pci_devices_and_advice() {
        let root = std::env::temp_dir().join(format!("quartz-pci-{}", std::process::id()));
        let add = |name: &str, class: &str, vendor: &str, driver: Option<&str>| {
            let d = root.join(name);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("class"), class).unwrap();
            std::fs::write(d.join("vendor"), vendor).unwrap();
            std::fs::write(d.join("device"), "0x2204\n").unwrap();
            if let Some(n) = driver {
                std::os::unix::fs::symlink(format!("/sys/bus/pci/drivers/{n}"), d.join("driver"))
                    .unwrap();
            }
        };
        add("0000:00:02.0", "0x030000\n", "0x10de\n", Some("nouveau"));
        add("0000:00:03.0", "0x028000\n", "0x14e4\n", None);
        add("0000:00:04.0", "0x010802\n", "0x144d\n", None);
        let found = devices(&root);
        assert_eq!(found.len(), 2);
        assert!(found[0].advice().unwrap().contains("NVIDIA"));
        assert!(found[1].advice().unwrap().contains("Broadcom"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn restores_beside_and_never_over() {
        let dir = std::env::temp_dir().join(format!("quartz-migawki-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = dir.join("snaps/2026-12-26_000500/ola");
        std::fs::create_dir_all(home.join("Dokumenty")).unwrap();
        std::fs::write(home.join("Dokumenty/list.txt"), "stare").unwrap();
        std::fs::create_dir_all(dir.join("snaps/2026-12-25_000500/inny")).unwrap();
        let found = super::snapshots(&dir.join("snaps"), Path::new("/var/home/ola"));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].date, "26.12.2026, 00:05");
        let chosen = [home.join("Dokumenty/list.txt")];
        let into = dir.join("Przywrócone");
        let folder = super::restore(&found[0], &chosen, &into).unwrap();
        super::restore(&found[0], &chosen, &into).unwrap();
        assert_eq!(std::fs::read_to_string(folder.join("Dokumenty/list.txt")).unwrap(), "stare");
        assert!(folder.join("Dokumenty/list.txt (2)").exists());
        assert!(super::restore(&found[0], std::slice::from_ref(&home), &into).is_err());
        assert!(super::restore(&found[0], &[dir.join("snaps")], &into).is_err());
        assert!(super::restore(&found[0], &[home.join("../inny")], &into).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reset_keeps_a_copy_and_the_keyboard() {
        let dir = std::env::temp_dir().join(format!("quartz-reset-{}", std::process::id()));
        let (skel, user) = (dir.join("skel"), dir.join("home"));
        std::fs::create_dir_all(&skel).unwrap();
        std::fs::create_dir_all(user.join("crystalde")).unwrap();
        std::fs::write(skel.join("config.toml"), "[general]\nterminal = \"lterm.desktop\"\n").unwrap();
        let broken = "[general]\nxkb_layout = \"de\"\nbroken";
        std::fs::write(user.join("crystalde/config.toml"), broken).unwrap();
        let backup = reset_desktop(&user, &skel, 7).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(backup.join("config.toml")).unwrap(), broken);
        assert_eq!(
            std::fs::read_to_string(user.join("crystalde/config.toml")).unwrap(),
            "[general]\nxkb_layout = \"de\"\nterminal = \"lterm.desktop\"\n"
        );
        assert_eq!(reset_desktop(&dir.join("pusty"), &skel, 8).unwrap(), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
