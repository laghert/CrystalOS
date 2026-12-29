//! Odczyt stanu systemu i sprzętu. Bez GTK i bez uprawnień roota, żeby dało się testować.

use serde::Deserialize;
use std::path::Path;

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
    /// Flatpaki, dla których czeka nowa wersja.
    pub apps: usize,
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

/// Sprawdza bez uprawnień roota i bez pobierania. `None`: nie udało się (zwykle brak sieci).
pub fn check(booted: Option<&Deployment>, bad: &str) -> Option<Check> {
    let system = match booted.and_then(|d| Some((d, d.remote_image()?))) {
        Some((d, image)) => {
            let url = format!("docker://{image}");
            let remote = output("skopeo", &["inspect", "--format", "{{.Digest}}", &url])?;
            compare(&d.container_image_reference_digest, &remote, bad)
        }
        None => SystemUpdate::Current,
    };
    let apps = output(
        "flatpak",
        &["remote-ls", "--updates", "--app", "--columns=application"],
    )?;
    Some(Check {
        system,
        apps: apps.lines().filter(|l| !l.is_empty()).count(),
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

/// Odkłada ustawienia pulpitu do kopii. Zwraca jej ścieżkę albo `None`, gdy nie było czego ruszać.
pub fn reset_desktop(config: &Path, stamp: u64) -> std::io::Result<Option<std::path::PathBuf>> {
    let current = config.join("crystalde");
    if !current.is_dir() {
        return Ok(None);
    }
    let backup = config.join(format!("crystalde.kopia-{stamp}"));
    std::fs::rename(current, &backup)?;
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
    fn reset_keeps_a_copy() {
        let dir = std::env::temp_dir().join(format!("quartz-reset-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("crystalde")).unwrap();
        std::fs::write(dir.join("crystalde/config.toml"), "x").unwrap();
        let backup = reset_desktop(&dir, 7).unwrap().unwrap();
        assert_eq!(
            std::fs::read_to_string(backup.join("config.toml")).unwrap(),
            "x"
        );
        assert_eq!(reset_desktop(&dir, 8).unwrap(), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
