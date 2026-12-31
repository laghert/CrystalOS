//! Diagnostyka systemu i generowanie zanonimizowanego raportu do pomocy.
//! Bez GTK i bez uprawnień roota, żeby całość dała się łatwo testować.

use crate::system;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckItem {
    pub title: &'static str,
    pub detail: String,
    pub level: Level,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskUsage {
    pub mount: String,
    pub total_bytes: u64,
    pub avail_bytes: u64,
}

impl DiskUsage {
    pub fn used_percent(&self) -> u64 {
        if self.total_bytes == 0 {
            return 0;
        }
        let used = self.total_bytes.saturating_sub(self.avail_bytes);
        (used.saturating_mul(100)) / self.total_bytes
    }

    pub fn human_avail(&self) -> String {
        format_bytes(self.avail_bytes)
    }

    pub fn human_total(&self) -> String {
        format_bytes(self.total_bytes)
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const KIB: f64 = 1024.0;
    if bytes as f64 >= GIB {
        format!("{:.1} GB", bytes as f64 / GIB).replace('.', ",")
    } else if bytes as f64 >= MIB {
        format!("{:.0} MB", bytes as f64 / MIB)
    } else if bytes as f64 >= KIB {
        format!("{:.0} KB", bytes as f64 / KIB)
    } else {
        format!("{bytes} B")
    }
}

/// Parsuje wyjście `df -B1 --output=target,size,avail <ścieżka>`.
pub fn parse_df(output: &str) -> Option<DiskUsage> {
    let line = output.lines().nth(1)?;
    let mut parts = line.split_whitespace();
    let mount = parts.next()?.to_string();
    let total_bytes = parts.next()?.parse::<u64>().ok()?;
    let avail_bytes = parts.next()?.parse::<u64>().ok()?;
    Some(DiskUsage {
        mount,
        total_bytes,
        avail_bytes,
    })
}

pub fn disk_usage(path: &Path) -> Option<DiskUsage> {
    let out = Command::new("df")
        .args(["-B1", "--output=target,size,avail"])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_df(&String::from_utf8_lossy(&out.stdout))
}

/// Usuwa nazwę użytkownika i ścieżki domowe z tekstu raportu.
pub fn sanitize(text: &str, home: Option<&str>, user: Option<&str>) -> String {
    let mut out = text.to_string();
    if let Some(h) = home.filter(|s| !s.is_empty()) {
        out = out.replace(h, "~");
    }
    if let Some(u) = user.filter(|s| !s.is_empty() && s.len() >= 3) {
        out = out.replace(u, "<uzytkownik>");
    }
    out
}

fn cmd_out(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new("timeout")
        .arg("8")
        .arg(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    out.status.success().then_some(text)
}

pub fn run_checks() -> Vec<CheckItem> {
    let mut items = Vec::new();

    // 1. Internet
    let net = cmd_out("nmcli", &["-t", "-f", "CONNECTIVITY", "general"]);
    items.push(match net.as_deref() {
        Some("full") => CheckItem {
            title: "Internet",
            detail: "Połączenie działa prawidłowo.".into(),
            level: Level::Ok,
        },
        Some("limited") | Some("portal") => CheckItem {
            title: "Internet",
            detail: "Sieć jest podłączona, ale może wymagać logowania albo nie ma dostępu do internetu.".into(),
            level: Level::Warn,
        },
        Some("none") => CheckItem {
            title: "Internet",
            detail: "Brak połączenia z siecią. Sprawdź Wi-Fi lub kabel.".into(),
            level: Level::Error,
        },
        _ => CheckItem {
            title: "Internet",
            detail: "Nie udało się sprawdzić stanu sieci (brak NetworkManager).".into(),
            level: Level::Warn,
        },
    });

    // 2. Miejsce na dysku z danymi (/var)
    let data_path = if Path::new("/var").is_dir() {
        Path::new("/var")
    } else {
        Path::new("/")
    };
    if let Some(du) = disk_usage(data_path) {
        const FIVE_GIB: u64 = 5 * 1024 * 1024 * 1024;
        let used = du.used_percent();
        let (level, extra) = if du.avail_bytes < FIVE_GIB || used >= 92 {
            (Level::Error, " — kończy się miejsce, warto wyczyścić stare dane.")
        } else if used >= 80 {
            (Level::Warn, " — powoli zapełnia się.")
        } else {
            (Level::Ok, "")
        };
        items.push(CheckItem {
            title: "Miejsce na dysku",
            detail: format!("Wolne: {} z {} (zajęte {used}%){extra}", du.human_avail(), du.human_total()),
            level,
        });
    }

    // 3. Dźwięk (PipeWire / WirePlumber)
    let audio = cmd_out("wpctl", &["status"]);
    items.push(match audio {
        Some(text) if text.contains("Sinks:") => CheckItem {
            title: "Dźwięk",
            detail: "Usługa dźwięku (PipeWire) działa.".into(),
            level: Level::Ok,
        },
        Some(_) => CheckItem {
            title: "Dźwięk",
            detail: "PipeWire działa, ale nie widzę wyjść dźwięku. Sprawdź głośniki lub słuchawki.".into(),
            level: Level::Warn,
        },
        None => CheckItem {
            title: "Dźwięk",
            detail: "Nie udało się sprawdzić usługi dźwięku.".into(),
            level: Level::Warn,
        },
    });

    // 4. Bluetooth
    if let Some(bt) = cmd_out("bluetoothctl", &["show"]) {
        let powered = bt.lines().any(|l| l.trim() == "Powered: yes");
        items.push(CheckItem {
            title: "Bluetooth",
            detail: if powered {
                "Włączony i gotowy.".into()
            } else {
                "Wyłączony.".into()
            },
            level: Level::Ok,
        });
    }

    // 5. Sterowniki grafiki i sieci
    let devices = system::devices(Path::new("/sys/bus/pci/devices"));
    let missing = devices.iter().filter(|d| d.driver.is_none()).count();
    items.push(if missing == 0 {
        CheckItem {
            title: "Sterowniki",
            detail: "Wszystkie wykryte karty graficzne i sieciowe mają sterowniki.".into(),
            level: Level::Ok,
        }
    } else {
        CheckItem {
            title: "Sterowniki",
            detail: format!("Brakuje sterownika dla {missing} urządzeń. Zajrzyj do zakładki „Sprzęt”."),
            level: Level::Warn,
        }
    });

    // 6. Usługi z błędem (systemd)
    let failed_sys = cmd_out("systemctl", &["--failed", "--no-legend", "--plain"]).unwrap_or_default();
    let failed_usr = cmd_out("systemctl", &["--user", "--failed", "--no-legend", "--plain"]).unwrap_or_default();
    let sys_count = failed_sys.lines().filter(|l| !l.trim().is_empty()).count();
    let usr_count = failed_usr.lines().filter(|l| !l.trim().is_empty()).count();
    let total_failed = sys_count + usr_count;
    items.push(if total_failed == 0 {
        CheckItem {
            title: "Usługi systemowe",
            detail: "Żadna usługa nie zgłasza błędu.".into(),
            level: Level::Ok,
        }
    } else {
        CheckItem {
            title: "Usługi systemowe",
            detail: format!("Błędy w {total_failed} usługach (system: {sys_count}, sesja: {usr_count})."),
            level: Level::Warn,
        }
    });

    // 7. Bateria (jeśli to laptop)
    if let Some(bat) = battery_info(Path::new("/sys/class/power_supply")) {
        items.push(bat);
    }

    items
}

fn battery_info(root: &Path) -> Option<CheckItem> {
    let entry = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("BAT"))?;
    let p = entry.path();
    let read_u64 = |name: &str| std::fs::read_to_string(p.join(name)).ok()?.trim().parse::<u64>().ok();
    let capacity = read_u64("capacity")?;
    let full = read_u64("energy_full").or_else(|| read_u64("charge_full"));
    let design = read_u64("energy_full_design").or_else(|| read_u64("charge_full_design"));
    let (health_text, level) = match (full, design) {
        (Some(f), Some(d)) if d > 0 => {
            let pct = (f.saturating_mul(100) / d).min(100);
            let lvl = if pct < 60 { Level::Warn } else { Level::Ok };
            (format!(", kondycja: {pct}%"), lvl)
        }
        _ => (String::new(), Level::Ok),
    };
    Some(CheckItem {
        title: "Bateria",
        detail: format!("Naładowanie: {capacity}%{health_text}"),
        level,
    })
}

/// Tworzy zanonimizowany raport tekstowy i zapisuje go w `dest_dir`.
pub fn generate_report(dest_dir: &Path, stamp: &str) -> Result<PathBuf, String> {
    let home = std::env::var("HOME").ok();
    let user = std::env::var("USER").ok();
    let mut lines = Vec::new();
    lines.push("Raport diagnostyczny CrystalOS (bez haseł i nazwy użytkownika)".to_string());
    lines.push(format!("Data: {stamp}"));
    lines.push(String::new());

    if let Ok(os) = std::fs::read_to_string("/etc/os-release") {
        lines.push("=== System ===".into());
        for l in os.lines() {
            if l.starts_with("PRETTY_NAME=") || l.starts_with("VERSION_ID=") || l.starts_with("VARIANT=") {
                lines.push(l.to_string());
            }
        }
    }
    if let Some(k) = cmd_out("uname", &["-r"]) {
        lines.push(format!("Jądro: {k}"));
    }
    lines.push(String::new());

    lines.push("=== Wyniki sprawdzenia ===".into());
    for item in run_checks() {
        let tag = match item.level {
            Level::Ok => "OK",
            Level::Warn => "UWAGA",
            Level::Error => "BŁĄD",
        };
        lines.push(format!("[{tag}] {}: {}", item.title, item.detail));
    }
    lines.push(String::new());

    lines.push("=== Urządzenia graficzne i sieciowe ===".into());
    for d in system::devices(Path::new("/sys/bus/pci/devices")) {
        lines.push(format!(
            "{:?} {:04x}:{:04x} ({}) sterownik: {}",
            d.class,
            d.vendor,
            d.product,
            d.vendor_name(),
            d.driver.as_deref().unwrap_or("BRAK")
        ));
    }
    lines.push(String::new());

    if let Some(status) = cmd_out("rpm-ostree", &["status"]) {
        lines.push("=== rpm-ostree ===".into());
        lines.push(status);
        lines.push(String::new());
    }

    if let Some(failed) = cmd_out("systemctl", &["--failed", "--no-legend", "--plain"])
        && !failed.is_empty()
    {
        lines.push("=== Usługi systemowe z błędem ===".into());
        lines.push(failed);
        lines.push(String::new());
    }

    if let Some(journal) = cmd_out("journalctl", &["-b", "-p", "err", "-n", "40", "--no-pager"])
        && !journal.is_empty()
    {
        lines.push("=== Ostatnie błędy z bieżącego uruchomienia ===".into());
        lines.push(journal);
        lines.push(String::new());
    }

    let raw = lines.join("\n");
    let clean = sanitize(&raw, home.as_deref(), user.as_deref());
    std::fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
    let path = dest_dir.join(format!("raport-crystalos-{stamp}.txt"));
    std::fs::write(&path, clean).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_df_output() {
        let sample = "Mounted on     1B-blocks        Avail\n/var        100000000000  25000000000\n";
        let du = parse_df(sample).unwrap();
        assert_eq!(du.mount, "/var");
        assert_eq!(du.total_bytes, 100_000_000_000);
        assert_eq!(du.avail_bytes, 25_000_000_000);
        assert_eq!(du.used_percent(), 75);
        assert!(parse_df("empty").is_none());
    }

    #[test]
    fn formats_bytes_readable() {
        assert_eq!(format_bytes(500), "500 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5 MB");
        assert_eq!(format_bytes(10 * 1024 * 1024 * 1024), "10,0 GB");
    }

    #[test]
    fn sanitizes_home_and_username() {
        let raw = "Błąd w /var/home/janek/Dokumenty dla użytkownika janek";
        let clean = sanitize(raw, Some("/var/home/janek"), Some("janek"));
        assert_eq!(clean, "Błąd w ~/Dokumenty dla użytkownika <uzytkownik>");
    }
}
