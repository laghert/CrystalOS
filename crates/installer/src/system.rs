//! Odczyt stanu maszyny: dyski, partycje, sieci, GPU.

use crate::i18n::{tr, trf};
use serde_json::Value;
use std::process::Command;

pub struct Device {
    pub path: String,
    pub size_mb: u64,
    pub label: String,
    /// Nazwa modelu albo system plików partycji.
    pub model: String,
    /// „NVMe”, „SSD”, „Dysk talerzowy” albo „USB” (dla całych dysków).
    pub medium: &'static str,
    /// Co teraz jest na dysku, ludzkimi słowami.
    pub contents: String,
}

fn output(argv: &[&str]) -> String {
    Command::new(argv[0])
        .args(&argv[1..])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// NAME musi być na liście: bez niego lsblk zwraca płaską listę i nie widać, że dysk ma
/// zamontowane partycje.
const COLUMNS: &str = "NAME,PATH,SIZE,TYPE,MODEL,FSTYPE,MOUNTPOINTS,RO,ROTA,TRAN";

/// Dyski bez zamontowanych partycji (pendrive z instalatorem odpada) albo partycje.
pub fn block_devices(kind: &str) -> Vec<Device> {
    let json = output(&["lsblk", "-J", "-b", "-o", COLUMNS]);
    let v: Value = serde_json::from_str(&json).unwrap_or_default();
    let mut out = Vec::new();
    for disk in v["blockdevices"].as_array().into_iter().flatten() {
        collect(disk, kind, &mut out);
    }
    out
}

/// Zmyślone dyski do oglądania ekranu w trybie na sucho.
pub fn example_disks() -> Vec<Device> {
    let disk = |path: &str, gb: u64, model: &str, medium, contents: &str| Device {
        path: path.into(),
        size_mb: gb * 1024,
        label: format!("{path}  •  {gb} GB  {model}"),
        model: model.into(),
        medium,
        contents: contents.into(),
    };
    vec![
        disk("/dev/przyklad1", 476, tr("Przykładowy dysk NVMe"), "NVMe", &trf("Teraz są tu: {what}", &[("what", tr("Windows albo dane z Windowsa"))])),
        disk("/dev/przyklad2", 931, tr("Przykładowy dysk na dane"), tr("Dysk talerzowy"), tr("Wygląda na pusty")),
    ]
}

fn mounted(v: &Value) -> bool {
    v["mountpoints"].as_array().is_some_and(|m| m.iter().filter_map(Value::as_str).any(|p| !p.starts_with("/run/crystalos-files/")))
        || v["children"].as_array().is_some_and(|c| c.iter().any(mounted))
}

fn medium(v: &Value) -> &'static str {
    match v["tran"].as_str() {
        Some("usb") => "USB",
        Some("nvme") => "NVMe",
        _ if v["rota"].as_bool() == Some(true) => "Dysk talerzowy",
        _ => "SSD",
    }
}

/// Streszczenie systemów plików na dysku, żeby było widać, co się skasuje.
fn contents(v: &Value) -> String {
    fn walk(v: &Value, found: &mut Vec<&'static str>) {
        let name = match v["fstype"].as_str() {
            Some("ntfs") | Some("BitLocker") => Some(tr("Windows albo dane z Windowsa")),
            Some("ext4" | "btrfs" | "xfs") => Some(tr("Linux albo dane z Linuksa")),
            Some("crypto_LUKS") => Some(tr("zaszyfrowane dane")),
            Some("apfs" | "hfsplus") => Some(tr("dane z macOS")),
            Some("exfat") => Some(tr("pliki (exFAT)")),
            _ => None,
        };
        if let Some(n) = name.filter(|n| !found.contains(n)) {
            found.push(n);
        }
        for c in v["children"].as_array().into_iter().flatten() {
            walk(c, found);
        }
    }
    let mut found = Vec::new();
    walk(v, &mut found);
    if found.is_empty() { tr("Wygląda na pusty").into() } else { trf("Teraz są tu: {what}", &[("what", &found.iter().map(|f| tr(f)).collect::<Vec<_>>().join(", "))]) }
}

fn collect(v: &Value, kind: &str, out: &mut Vec<Device>) {
    let path = v["path"].as_str().unwrap_or_default();
    let skip = ["/dev/zram", "/dev/loop", "/dev/sr", "/dev/fd", "/dev/ram"].iter().any(|p| path.starts_with(p));
    if v["type"].as_str() == Some(kind) && !skip && !mounted(v) && v["ro"].as_bool() != Some(true) {
        let size_mb = v["size"].as_u64().unwrap_or(0) / 1_048_576;
        let extra = v["model"].as_str().or(v["fstype"].as_str()).unwrap_or("").trim();
        out.push(Device {
            path: path.into(),
            size_mb,
            label: format!("{path}  •  {}  {extra}", crystalos_core::size::human(size_mb)),
            model: extra.to_string(),
            medium: medium(v),
            contents: contents(v),
        });
    }
    for c in v["children"].as_array().into_iter().flatten() {
        collect(c, kind, out);
    }
}

pub struct Wifi {
    pub ssid: String,
    pub signal: u8,
    pub secured: bool,
    pub active: bool,
}

/// Rozbija linię `nmcli -t`, w której dwukropki w wartościach są poprzedzone `\`.
fn split_terse(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => fields.last_mut().expect("niepusta").extend(chars.next()),
            ':' => fields.push(String::new()),
            c => fields.last_mut().expect("niepusta").push(c),
        }
    }
    fields
}

pub fn wifi_list() -> Vec<Wifi> {
    let mut out: Vec<Wifi> = Vec::new();
    for line in output(&["nmcli", "-t", "-f", "IN-USE,SIGNAL,SECURITY,SSID", "device", "wifi", "list"]).lines() {
        let f = split_terse(line);
        if f.len() < 4 || f[3].is_empty() || out.iter().any(|w| w.ssid == f[3]) {
            continue;
        }
        out.push(Wifi {
            ssid: f[3].clone(),
            signal: f[1].parse().unwrap_or(0),
            secured: !f[2].is_empty() && f[2] != "--",
            active: f[0] == "*",
        });
    }
    out
}

/// „full”, „limited”, „portal” albo „none” według NetworkManagera.
pub fn connectivity() -> String {
    output(&["nmcli", "-t", "-f", "CONNECTIVITY", "general"]).trim().to_string()
}

pub fn has_wifi() -> bool {
    output(&["nmcli", "-t", "-f", "TYPE", "device"]).lines().any(|l| l == "wifi")
}

pub fn online() -> bool {
    connectivity() == "full"
}

/// Co powiedzieć o takim stanie połączenia.
pub fn connectivity_text(state: &str) -> &'static str {
    match state {
        "full" => "Połączono z internetem",
        "portal" => "Ta sieć wymaga logowania na stronie (np. w hotelu). Wybierz inną.",
        "limited" => "Połączono z siecią, ale nie ma z niej internetu",
        _ => "Brak połączenia",
    }
}

/// Otwarte moduły NVIDII obsługują układy od Turinga (GTX 16xx, RTX) w górę; starsze zostają na
/// nouveau.
fn supported_nvidia(vendor: &str, class: &str, device: &str) -> bool {
    vendor == "0x10de"
        && class.starts_with("0x03")
        && u16::from_str_radix(device.trim_start_matches("0x"), 16).is_ok_and(|id| id >= 0x1e00)
}

pub fn has_nvidia() -> bool {
    let Ok(dir) = std::fs::read_dir("/sys/bus/pci/devices") else { return false };
    dir.flatten().any(|d| {
        let read = |f: &str| std::fs::read_to_string(d.path().join(f)).unwrap_or_default();
        supported_nvidia(read("vendor").trim(), &read("class"), read("device").trim())
    })
}

pub fn timezone() -> String {
    std::fs::read_link("/etc/localtime")
        .ok()
        .and_then(|p| p.to_str().and_then(|s| s.split("zoneinfo/").nth(1)).map(str::to_string))
        .filter(|z| z != "UTC" && z != "Etc/UTC")
        .unwrap_or_else(|| "Europe/Warsaw".into())
}

/// Wszystkie strefy czasowe, a gdy brakuje pliku systemowego, tylko polska.
pub fn timezones() -> Vec<String> {
    let table = std::fs::read_to_string("/usr/share/zoneinfo/tzdata.zi").unwrap_or_default();
    let mut zones: Vec<String> = table
        .lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            match f.next()? {
                "Z" => f.next(),
                "L" => f.nth(1),
                _ => None,
            }
        })
        .filter(|z| z.contains('/') && !z.starts_with("Etc/"))
        .map(str::to_string)
        .collect();
    if zones.is_empty() {
        zones.push("Europe/Warsaw".into());
    }
    zones.sort();
    zones.dedup();
    zones
}

/// Nazwa konta z imienia: „Łucja Żak” → „lucja”.
pub fn username_from(full: &str) -> String {
    let plain = |c: char| match c {
        'ą' => 'a', 'ć' => 'c', 'ę' => 'e', 'ł' => 'l', 'ń' => 'n', 'ó' | 'ö' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z', 'ä' => 'a', 'ü' => 'u', c => c,
    };
    let first = full.split_whitespace().next().unwrap_or_default().to_lowercase();
    let name: String = first.chars().map(plain).filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect();
    name.trim_start_matches(|c: char| c.is_ascii_digit()).chars().take(31).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn username_is_plain_ascii() {
        assert_eq!(super::username_from("Łucja Żak"), "lucja");
        assert_eq!(super::username_from("  Żółć"), "zolc");
        assert_eq!(super::username_from("7up"), "up");
        assert_eq!(super::username_from("李"), "");
        assert!(super::timezones().contains(&"Europe/Warsaw".to_string()));
    }

    #[test]
    fn terse_escapes() {
        assert_eq!(super::split_terse(r"*:70:WPA2:Dom\:5GHz"), ["*", "70", "WPA2", "Dom:5GHz"]);
    }
}

#[cfg(test)]
mod nvidia_tests {
    #[test]
    fn only_turing_and_newer_get_the_driver() {
        let gpu = |device| super::supported_nvidia("0x10de", "0x030000", device);
        assert!(gpu("0x2204") && gpu("0x1f82") && gpu("0x1e02"));
        assert!(!gpu("0x1c82") && !gpu("0x1d81") && !gpu(""));
        assert!(!super::supported_nvidia("0x10de", "0x040300", "0x2204"));
    }
}

#[cfg(test)]
mod contents_tests {
    #[test]
    fn says_what_will_be_lost() {
        let disk = serde_json::json!({"children": [{"fstype": "ntfs"}, {"fstype": "vfat"}, {"fstype": "ext4"}]});
        assert_eq!(super::contents(&disk), "Teraz są tu: Windows albo dane z Windowsa, Linux albo dane z Linuksa");
        assert_eq!(super::contents(&serde_json::json!({})), "Wygląda na pusty");
    }
}

#[cfg(test)]
mod lsblk_tests {
    #[test]
    fn disk_with_a_mounted_partition_is_not_offered() {
        assert!(super::COLUMNS.starts_with("NAME,"));
        let disk = serde_json::json!({"path": "/dev/sda", "type": "disk", "size": 1000, "children": [
            {"path": "/dev/sda1", "type": "part", "size": 500, "mountpoints": ["/home"]},
            {"path": "/dev/sda2", "type": "part", "size": 500, "mountpoints": [null]}]});
        let mut disks = Vec::new();
        super::collect(&disk, "disk", &mut disks);
        assert!(disks.is_empty());
        let mut parts = Vec::new();
        super::collect(&disk, "part", &mut parts);
        assert_eq!(parts.len(), 1);
    }
}
