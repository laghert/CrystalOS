//! Wybory użytkownika z instalatora. Przekazywane do backendu jako JSON przez stdin,
//! bo zawierają hasła (nigdy przez argumenty ani plik).

use crate::catalog::Catalog;
use serde::{Deserialize, Serialize};

pub const IMAGE_REPO: &str = "ghcr.io/laghert/crystalos";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallConfig {
    pub locale: String,
    pub keyboard: String,
    pub timezone: String,
    pub hostname: String,
    pub user: User,
    pub desktop: String,
    #[serde(default)]
    pub nvidia: bool,
    #[serde(default)]
    pub compat: Vec<String>,
    #[serde(default)]
    pub apps: Vec<String>,
    pub disk: Disk,
    /// Pliki z Windowsa do przeniesienia na nowe konto.
    #[serde(default)]
    pub transfer: Option<crate::migrate::Transfer>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct User {
    pub name: String,
    pub full_name: String,
    pub password: String,
    pub admin: bool,
    pub autologin: bool,
}

impl std::fmt::Debug for User {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "User({}, hasło ukryte)", self.name)
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum Disk {
    /// Cały dysk: EFI + /boot + Btrfs (subwolumeny root, home, swap).
    Auto { device: String, passphrase: Option<String>, swap_gb: u32 },
    /// Istniejące partycje wybrane przez użytkownika. Root musi być Btrfs.
    Manual {
        efi: String,
        format_efi: bool,
        boot: String,
        root: String,
        home: Option<HomePartition>,
        passphrase: Option<String>,
        swap_gb: u32,
    },
}

impl std::fmt::Debug for Disk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Disk::Auto { device, passphrase, swap_gb } => {
                write!(f, "Auto({device}, luks={}, swap={swap_gb})", passphrase.is_some())
            }
            Disk::Manual { efi, boot, root, .. } => write!(f, "Manual({efi}, {boot}, {root})"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomePartition {
    pub device: String,
    pub filesystem: String,
    pub format: bool,
}

impl Disk {
    pub fn passphrase(&self) -> Option<&str> {
        match self {
            Disk::Auto { passphrase, .. } | Disk::Manual { passphrase, .. } => passphrase.as_deref(),
        }
    }

    pub fn swap_gb(&self) -> u32 {
        match self {
            Disk::Auto { swap_gb, .. } | Disk::Manual { swap_gb, .. } => *swap_gb,
        }
    }
}

impl InstallConfig {
    /// Układy klawiatury nowego systemu: (XKB, opcje XKB, konsola). Sama cyrylica nie pozwoliłaby
    /// wpisać loginu ani hasła łacinką, więc ukraiński dostaje też „us” i przełącznik Alt+Shift.
    pub fn keymaps(&self) -> (&str, &str, &str) {
        match self.keyboard.as_str() {
            "ua" => ("us,ua", "grp:alt_shift_toggle", "us"),
            k => (k, "", k),
        }
    }

    pub fn image_tag(&self) -> String {
        if self.nvidia { format!("{}-nvidia", self.desktop) } else { self.desktop.clone() }
    }

    pub fn image_ref(&self) -> String {
        format!("{IMAGE_REPO}:{}", self.image_tag())
    }

    pub fn validate(&self, catalog: &Catalog) -> Result<(), String> {
        validate_hostname(&self.hostname)?;
        validate_username(&self.user.name)?;
        validate_password(&self.user.password)?;
        validate_full_name(&self.user.full_name)?;
        let safe = |s: &str, extra: &str| {
            !s.is_empty()
                && !s.contains("..")
                && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
        };
        if !safe(&self.locale, "_.-@") || !safe(&self.keyboard, "_-") || !safe(&self.timezone, "/_+-") {
            return Err("Niepoprawny język, klawiatura lub strefa czasowa.".into());
        }
        if catalog.desktop(&self.desktop).is_none() {
            return Err(format!("Nieznane środowisko: {}", self.desktop));
        }
        if let Some(c) = self.compat.iter().find(|c| catalog.compat(c).is_none()) {
            return Err(format!("Nieznany moduł zgodności: {c}"));
        }
        if let Some(a) = self.apps.iter().find(|a| catalog.app(a).is_none()) {
            return Err(format!("Nieznana aplikacja: {a}"));
        }
        if self.disk.passphrase().is_some_and(|p| p.chars().count() < 8) {
            return Err("Hasło szyfrowania musi mieć co najmniej 8 znaków.".into());
        }
        if self.disk.swap_gb() > 64 {
            return Err("Swap może mieć najwyżej 64 GB.".into());
        }
        match &self.disk {
            Disk::Auto { device, .. } => validate_device(device)?,
            Disk::Manual { efi, boot, root, home, .. } => {
                let mut all = vec![efi, boot, root];
                if let Some(h) = home {
                    if !["btrfs", "ext4", "xfs"].contains(&h.filesystem.as_str()) {
                        return Err("Partycja domowa: btrfs, ext4 albo xfs.".into());
                    }
                    all.push(&h.device);
                }
                for (i, d) in all.iter().enumerate() {
                    validate_device(d)?;
                    if all[..i].contains(d) {
                        return Err(format!("Partycja {d} jest przypisana dwa razy."));
                    }
                }
            }
        }
        if let Some(t) = &self.transfer {
            t.validate(&self.disk)?;
        }
        Ok(())
    }
}

pub fn validate_device(path: &str) -> Result<(), String> {
    let ok = path
        .strip_prefix("/dev/")
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric()));
    if ok { Ok(()) } else { Err(format!("Niepoprawne urządzenie: {path}")) }
}

pub fn validate_hostname(h: &str) -> Result<(), String> {
    let ok = !h.is_empty()
        && h.len() <= 63
        && !h.starts_with('-')
        && !h.ends_with('-')
        && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if ok { Ok(()) } else { Err("Nazwa komputera: litery bez polskich znaków, cyfry i myślnik.".into()) }
}

pub fn validate_username(u: &str) -> Result<(), String> {
    let ok = u.len() <= 32
        && u.starts_with(|c: char| c.is_ascii_lowercase())
        && u.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    if !ok {
        return Err("Nazwa użytkownika: małe litery, cyfry, _ i -, zaczyna się literą.".into());
    }
    if RESERVED_NAMES.contains(&u) {
        return Err(format!("Nazwa „{u}” jest zajęta przez system."));
    }
    Ok(())
}

/// Konta i grupy, które system już ma. `useradd` odmówiłby dopiero po skasowaniu dysku.
const RESERVED_NAMES: &[&str] = &[
    "abrt", "adm", "audio", "avahi", "bin", "cdrom", "chrony", "clock", "colord", "daemon", "dbus",
    "dialout", "disk", "dnsmasq", "flatpak", "floppy", "ftp", "games", "gdm", "geoclue", "halt",
    "input", "kmem", "kvm", "libvirt", "lightdm", "lock", "lp", "mail", "man", "mem", "nobody",
    "openvpn", "operator", "pesign", "pipewire", "plocate", "polkitd", "power", "qemu", "render",
    "root", "rpc", "rpcuser", "rtkit", "saned", "sddm", "setroubleshoot", "sgx", "shutdown", "src",
    "sshd", "sync", "sys", "tape", "tss", "tty", "unbound", "usbmuxd", "users", "utmp", "video",
    "wheel",
];

pub fn validate_full_name(name: &str) -> Result<(), String> {
    if name.contains([':', ',', '\n']) {
        return Err("Imię i nazwisko nie może zawierać dwukropka ani przecinka.".into());
    }
    Ok(())
}

pub fn validate_password(p: &str) -> Result<(), String> {
    if p.chars().count() < 4 {
        return Err("Hasło musi mieć co najmniej 4 znaki.".into());
    }
    if p.contains('\n') {
        return Err("Hasło nie może zawierać nowej linii.".into());
    }
    Ok(())
}

/// Konfiguracja przykładowa do testów i trybu „na sucho”.
pub fn sample() -> InstallConfig {
    InstallConfig {
        locale: "pl_PL.UTF-8".into(),
        keyboard: "pl".into(),
        timezone: "Europe/Warsaw".into(),
        hostname: "crystal".into(),
        user: User {
            name: "ola".into(),
            full_name: "Ola".into(),
            password: "tajne-haslo".into(),
            admin: true,
            autologin: false,
        },
        desktop: "crystalde".into(),
        nvidia: false,
        compat: vec!["appimage".into()],
        apps: vec!["firefox".into()],
        disk: Disk::Auto { device: "/dev/vda".into(), passphrase: None, swap_gb: 4 },
        transfer: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_dangerous_input() {
        let c = Catalog::builtin();
        assert!(sample().validate(&c).is_ok());
        for bad in ["root", "games", "mail", "video", "Ola", "a b", "-x", "ą"] {
            assert!(validate_username(bad).is_err(), "{bad}");
        }
        for bad in ["/dev/../etc", "/dev/sda;rm", "sda", "/dev/"] {
            assert!(validate_device(bad).is_err(), "{bad}");
        }
        let mut cfg = sample();
        cfg.timezone = "../../etc/shadow".into();
        assert!(cfg.validate(&c).is_err());
    }

    #[test]
    fn nvidia_selects_variant_and_debug_hides_secrets() {
        let mut cfg = sample();
        cfg.nvidia = true;
        assert_eq!(cfg.image_ref(), "ghcr.io/laghert/crystalos:crystalde-nvidia");
        assert!(!format!("{cfg:?}").contains("tajne"));
    }
}
