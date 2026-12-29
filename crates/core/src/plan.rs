//! Plan instalacji jako lista kroków. Ten sam plan jest wypisywany w trybie „na sucho”
//! i wykonywany przez backend, więc suchy przebieg pokazuje dokładnie to, co by się stało.

use crate::catalog::Catalog;
use crate::config::{Disk, InstallConfig};
use crate::migrate::{self, Transfer};

pub const TARGET: &str = "/run/crystalos/target";
pub const HOME: &str = "/run/crystalos/home";
const TOP: &str = "/run/crystalos/top";
const STORAGE: &str = "/var/lib/containers";

#[derive(Clone, PartialEq, Eq)]
pub enum Action {
    /// Polecenie bez powłoki. `stdin` może zawierać sekret i nigdy nie jest wypisywane.
    Run { argv: Vec<String>, stdin: Option<String> },
    MkDir(String),
    /// Zapis pliku; `{deploy}` i `{*_uuid}` są rozwijane przy wykonaniu.
    Write { path: String, content: String, mode: u32 },
    Symlink { target: String, link: String },
    /// Grupa może istnieć tylko w /usr/lib/group (systemy atomic): skopiuj ją do /etc/group.
    EnsureGroup { root: String, group: String },
    /// `openssl passwd` + `chpasswd -e`: hasło idzie wyłącznie przez stdin.
    SetPassword { root: String, user: String, password: String },
    /// Ustawia powłokę logowania, ale tylko gdy instalowany obraz ją ma. Starszy obraz bez niej
    /// zostawiłby konto, na które nie da się zalogować.
    PreferShell { root: String, user: String, shell: String },
    /// Kopiuje profile Wi-Fi z instalatora do nowego systemu.
    CopyNetworks { to: String },
    /// Przed kasowaniem: kopia plików z kasowanych partycji na dysk USB, sprawdzona bajt po bajcie.
    Stash { transfer: Box<Transfer> },
    /// Przenosi pliki do katalogu domowego: z dysku USB albo prosto z partycji, które zostały.
    Restore { transfer: Box<Transfer>, disk: Box<Disk>, home: String, locale: String },
}

#[derive(Clone)]
pub struct Step {
    pub title: String,
    pub weight: u32,
    pub actions: Vec<Action>,
}

fn run(argv: &[&str]) -> Action {
    Action::Run { argv: argv.iter().map(|s| s.to_string()).collect(), stdin: None }
}

fn run_stdin(argv: &[&str], stdin: &str) -> Action {
    Action::Run { argv: argv.iter().map(|s| s.to_string()).collect(), stdin: Some(stdin.into()) }
}

fn write(path: impl Into<String>, content: impl Into<String>) -> Action {
    Action::Write { path: path.into(), content: content.into(), mode: 0o644 }
}

/// Nazwa partycji: /dev/sda1, ale /dev/nvme0n1p1.
pub fn partition(device: &str, n: u8) -> String {
    let sep = if device.ends_with(|c: char| c.is_ascii_digit()) { "p" } else { "" };
    format!("{device}{sep}{n}")
}

struct Layout {
    efi: String,
    boot: String,
    root: String,
}

pub struct Options {
    /// Obraz do pobrania (domyślnie ten sam, który system będzie potem aktualizował).
    pub source_image: Option<String>,
}

pub fn build(catalog: &Catalog, cfg: &InstallConfig, opts: &Options) -> Result<Vec<Step>, String> {
    cfg.validate(catalog)?;
    // Obraz z płyty („oci:…”) trafia do magazynu pod tą samą nazwą co z rejestru, więc dalsza
    // instalacja i późniejsze aktualizacje wyglądają tak samo.
    let embedded = opts.source_image.as_deref().filter(|s| s.starts_with("oci:"));
    let image = match embedded {
        Some(_) => cfg.image_ref(),
        None => opts.source_image.clone().unwrap_or_else(|| cfg.image_ref()),
    };
    let mut steps = Vec::new();

    // --- Kopia plików, zanim cokolwiek zostanie skasowane ---
    let transfer = cfg.transfer.as_ref().filter(|t| !t.items.is_empty());
    if let Some(t) = transfer.filter(|t| t.stashed(&cfg.disk).next().is_some()) {
        let only = Transfer { items: t.stashed(&cfg.disk).cloned().collect(), stash: t.stash.clone() };
        steps.push(Step { title: "Kopia Twoich plików na dysk USB".into(), weight: 30, actions: vec![Action::Stash { transfer: Box::new(only) }] });
    }

    // --- Partycje ---
    let mut prep = Vec::new();
    let mut format_efi = true;
    let layout = match &cfg.disk {
        Disk::Auto { device, .. } => {
            prep.push(run(&["wipefs", "--all", "--force", device]));
            prep.push(run(&["sgdisk", "--zap-all", device]));
            // Mała partycja na GRUB-a dla komputerów bez UEFI; numer 4, żeby reszta się nie przesunęła.
            prep.push(run(&["sgdisk", "-n4:0:+1M", "-t4:ef02", "-c4:bios", device]));
            prep.push(run(&[
                "sgdisk",
                "-n1:0:+1G", "-t1:ef00", "-c1:EFI",
                "-n2:0:+2G", "-t2:ea00", "-c2:boot",
                "-n3:0:0", "-t3:8304", "-c3:crystalos",
                device,
            ]));
            prep.push(run(&["udevadm", "settle"]));
            Layout { efi: partition(device, 1), boot: partition(device, 2), root: partition(device, 3) }
        }
        Disk::Manual { efi, boot, root, format_efi: f, .. } => {
            format_efi = *f;
            Layout { efi: efi.clone(), boot: boot.clone(), root: root.clone() }
        }
    };
    if format_efi {
        prep.push(run(&["mkfs.vfat", "-F32", "-n", "EFI", &layout.efi]));
    }
    prep.push(run(&["mkfs.ext4", "-F", "-L", "boot", &layout.boot]));
    let root_dev = match cfg.disk.passphrase() {
        Some(pass) => {
            prep.push(run_stdin(&["cryptsetup", "luksFormat", "--batch-mode", "--type", "luks2", "--key-file=-", &layout.root], pass));
            prep.push(run_stdin(&["cryptsetup", "open", "--key-file=-", &layout.root, "cryptroot"], pass));
            "/dev/mapper/cryptroot".to_string()
        }
        None => layout.root.clone(),
    };
    prep.push(run(&["mkfs.btrfs", "-f", "-L", "crystalos", &root_dev]));
    steps.push(Step { title: "Przygotowanie dysku".into(), weight: 5, actions: prep });

    // --- Subwolumeny i montowanie ---
    let swap = cfg.disk.swap_gb();
    let separate_home = matches!(&cfg.disk, Disk::Manual { home: Some(_), .. });
    let mut mount = vec![Action::MkDir(TOP.into()), run(&["mount", &root_dev, TOP])];
    let mut subvols = vec!["root", "scratch"];
    if !separate_home {
        subvols.push("home");
    }
    if swap > 0 {
        subvols.push("swap");
    }
    for s in &subvols {
        mount.push(run(&["btrfs", "subvolume", "create", &format!("{TOP}/{s}")]));
    }
    if swap > 0 {
        mount.push(run(&["btrfs", "filesystem", "mkswapfile", "--size", &format!("{swap}g"), &format!("{TOP}/swap/swapfile")]));
    }
    mount.extend([
        Action::MkDir(TARGET.into()),
        run(&["mount", "-o", "subvol=root,compress=zstd:1", &root_dev, TARGET]),
        Action::MkDir(format!("{TARGET}/boot")),
        run(&["mount", &layout.boot, &format!("{TARGET}/boot")]),
        Action::MkDir(format!("{TARGET}/boot/efi")),
        run(&["mount", &layout.efi, &format!("{TARGET}/boot/efi")]),
        Action::MkDir(HOME.into()),
    ]);
    match &cfg.disk {
        Disk::Manual { home: Some(h), .. } => {
            if h.format {
                let force = if h.filesystem == "ext4" { "-F" } else { "-f" };
                mount.push(run(&[&format!("mkfs.{}", h.filesystem), force, &h.device]));
            }
            mount.push(run(&["mount", &h.device, HOME]));
        }
        _ => mount.push(run(&["mount", "-o", "subvol=home,compress=zstd:1", &root_dev, HOME])),
    }
    // Pobrany obraz trafia na dysk docelowy, nie do RAM-u środowiska instalacyjnego.
    mount.extend([
        Action::MkDir(STORAGE.into()),
        run(&["mount", "-o", "subvol=scratch", &root_dev, STORAGE]),
        Action::MkDir(format!("{STORAGE}/tmp")),
        // bootc rozpakowuje warstwy przez /var/tmp, który w instalatorze leży w RAM-ie.
        run(&["mount", "--bind", &format!("{STORAGE}/tmp"), "/var/tmp"]),
    ]);
    steps.push(Step { title: "Montowanie systemów plików".into(), weight: 3, actions: mount });

    // --- Obraz ---
    steps.push(Step {
        title: format!("Pobieranie systemu ({})", cfg.image_tag()),
        weight: 55,
        actions: vec![match embedded {
            Some(source) => run(&["skopeo", "copy", source, &format!("containers-storage:{image}")]),
            None => run(&["podman", "pull", &image]),
        }],
    });

    let mut install: Vec<String> = [
        "podman", "run", "--rm", "--privileged", "--pid=host",
        "--security-opt", "label=type:unconfined_t",
        "-v", "/dev:/dev",
        "-v", "/var/lib/containers:/var/lib/containers",
        "-v", "/var/lib/containers/tmp:/var/tmp",
        "-v", "/run/crystalos/target:/target",
        &image,
        "bootc", "install", "to-filesystem",
        "--target-imgref", &cfg.image_ref(),
        "--skip-fetch-check",
        // Finalizacja montuje Btrfs tylko do odczytu, co się nie uda, póki leży na nim
        // pobrany obraz. Trim robimy sami.
        "--skip-finalize",
        "--root-mount-spec", "UUID={root_uuid}",
        "--boot-mount-spec", "UUID={boot_uuid}",
        "--karg", "rootflags=subvol=root,compress=zstd:1",
        "--karg", "rw",
        "--karg", "quiet",
        "--karg", "rhgb",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let mut kargs = Vec::new();
    if !separate_home {
        kargs.push("systemd.mount-extra=UUID={root_uuid}:/var/home:btrfs:subvol=home,compress=zstd".to_string());
    } else if let Disk::Manual { home: Some(h), .. } = &cfg.disk {
        kargs.push(format!("systemd.mount-extra=UUID={{home_uuid}}:/var/home:{}", h.filesystem));
    }
    if swap > 0 {
        kargs.push("systemd.mount-extra=UUID={root_uuid}:/var/swap:btrfs:subvol=swap".into());
        kargs.push("systemd.swap-extra=/var/swap/swapfile".into());
    }
    if cfg.disk.passphrase().is_some() {
        kargs.push("rd.luks.name={luks_uuid}=cryptroot".into());
        // Obraz startowy jest wspólny dla wszystkich i nie zna układu klawiatury, a bez tego
        // hasło do dysku wpisywałoby się jak na klawiaturze US.
        kargs.push(format!("vconsole.keymap={}", cfg.keymaps().2));
    }
    if cfg.nvidia {
        kargs.extend(["rd.driver.blacklist=nouveau".into(), "modprobe.blacklist=nouveau".into(), "nvidia-drm.modeset=1".into()]);
    }
    for k in kargs {
        install.push("--karg".into());
        install.push(k);
    }
    install.push("/target".into());
    steps.push(Step {
        title: "Instalowanie systemu i programu rozruchowego".into(),
        weight: 25,
        actions: vec![Action::Run { argv: install, stdin: None }, run(&["fstrim", TARGET])],
    });

    // --- Konfiguracja ---
    let d = "{deploy}";
    let lang = &cfg.locale;
    let (kb, kb_options, console) = cfg.keymaps();
    let (xorg_options, env_options, vc_options) = if kb_options.is_empty() {
        Default::default()
    } else {
        (
            format!("    Option \"XkbOptions\" \"{kb_options}\"\n"),
            format!("XKB_DEFAULT_OPTIONS={kb_options}\n"),
            format!("XKBOPTIONS={kb_options}\n"),
        )
    };
    let user = &cfg.user.name;
    let mut conf = vec![
        write(format!("{d}/etc/hostname"), format!("{}\n", cfg.hostname)),
        write(format!("{d}/etc/locale.conf"), format!("LANG={lang}\n")),
        write(format!("{d}/etc/vconsole.conf"), format!("KEYMAP={console}\nXKBLAYOUT={kb}\n{vc_options}")),
        write(
            format!("{d}/etc/X11/xorg.conf.d/00-keyboard.conf"),
            format!("Section \"InputClass\"\n    Identifier \"keyboard\"\n    MatchIsKeyboard \"on\"\n    Option \"XkbLayout\" \"{kb}\"\n{xorg_options}EndSection\n"),
        ),
        write(format!("{d}/etc/environment.d/50-crystalos-keyboard.conf"), format!("XKB_DEFAULT_LAYOUT={kb}\n{env_options}")),
        Action::Symlink { target: format!("../usr/share/zoneinfo/{}", cfg.timezone), link: format!("{d}/etc/localtime") },
    ];
    let mut useradd = vec![
        "useradd", "--root", d, "--uid", "1000", "--user-group", "--no-create-home",
        "--home-dir",
    ];
    let home_dir = format!("/var/home/{user}");
    useradd.extend([home_dir.as_str(), "--shell", "/bin/bash", "--comment", &cfg.user.full_name]);
    if cfg.user.admin {
        conf.push(Action::EnsureGroup { root: d.into(), group: "wheel".into() });
        useradd.extend(["--groups", "wheel"]);
    }
    useradd.push(user);
    conf.push(run(&useradd));
    conf.push(Action::PreferShell { root: d.into(), user: user.clone(), shell: "/usr/bin/zsh".into() });
    conf.push(Action::SetPassword { root: d.into(), user: user.clone(), password: cfg.user.password.clone() });

    let user_home = format!("{HOME}/{user}");
    // Katalog domowy może już istnieć (partycja bez formatowania): zwykłe „cp -a skel ~” zrobiłoby
    // wtedy ~/skel. Kopiujemy zawartość i nie nadpisujemy niczego, co już tam jest.
    conf.push(run(&["cp", "-a", "--update=none", &format!("{d}/etc/skel/."), &user_home]));
    if cfg.desktop == "crystalde" {
        // Powłoka ma własny układ klawiatury i domyślnie zakłada polski.
        conf.push(run(&[
            "sed", "-i",
            "-e", "/^xkb_layout/d",
            "-e", &format!("/^\\[general\\]/a xkb_layout = \"{kb}\""),
            &format!("{user_home}/.config/crystalde/config.toml"),
        ]));
    }
    conf.push(run(&["chmod", "700", &user_home]));
    conf.push(run(&["chown", "-R", "1000:1000", &user_home]));
    let contexts = format!("{d}/etc/selinux/targeted/contexts/files/file_contexts");

    let dm = &catalog.desktop(&cfg.desktop).expect("sprawdzone w validate").display_manager;
    if cfg.user.autologin {
        let session = match cfg.desktop.as_str() {
            "crystalde" => "crystalde",
            "kde" => "plasma",
            "gnome" => "gnome",
            _ => "xfce",
        };
        conf.push(match dm.as_str() {
            "sddm" => write(format!("{d}/etc/sddm.conf.d/10-autologin.conf"), format!("[Autologin]\nUser={user}\nSession={session}.desktop\n")),
            "gdm" => write(format!("{d}/etc/gdm/custom.conf"), format!("[daemon]\nAutomaticLoginEnable=True\nAutomaticLogin={user}\n")),
            _ => write(format!("{d}/etc/lightdm/lightdm.conf.d/10-autologin.conf"), format!("[Seat:*]\nautologin-user={user}\nautologin-session={session}\n")),
        });
    }

    let tasks = serde_json::json!({ "compat": cfg.compat, "apps": cfg.apps });
    conf.push(write(format!("{d}/etc/crystalos/firstboot.json"), format!("{tasks}\n")));
    conf.push(Action::CopyNetworks { to: format!("{d}/etc/NetworkManager/system-connections") });
    // Pliki utworzone z zewnątrz muszą dostać etykiety SELinux nowego systemu.
    // -c: sprawdzaj etykiety względem polityki nowego systemu, nie instalatora.
    conf.push(run(&["setfiles", "-F", "-c", "{policy}", "-r", d, &contexts, &format!("{d}/etc")]));
    conf.push(run(&["chcon", "-R", "-t", "user_home_t", &user_home]));
    conf.push(run(&["chcon", "-t", "user_home_dir_t", &user_home]));
    steps.push(Step { title: "Konfigurowanie konta i ustawień".into(), weight: 7, actions: conf });

    // --- Sprzątanie ---
    let mut free = vec![
        run(&["umount", "/var/tmp"]),
        run(&["umount", "--recursive", STORAGE]),
        run(&["btrfs", "subvolume", "delete", "--recursive", &format!("{TOP}/scratch")]),
    ];
    // Pliki dopiero teraz, gdy pobrany obraz nie zajmuje już miejsca na dysku.
    if let Some(t) = transfer {
        free.push(run(&["btrfs", "subvolume", "sync", TOP]));
        steps.push(Step { title: "Zwalnianie miejsca".into(), weight: 1, actions: std::mem::take(&mut free) });
        steps.push(Step {
            title: "Przenoszenie Twoich plików".into(),
            weight: 30,
            actions: vec![
                Action::Restore { transfer: Box::new(t.clone()), disk: Box::new(cfg.disk.clone()), home: user_home.clone(), locale: cfg.locale.clone() },
                run(&["chown", "-R", "1000:1000", &user_home]),
                run(&["chcon", "-R", "-t", "user_home_t", &user_home]),
                run(&["chcon", "-t", "user_home_dir_t", &user_home]),
            ],
        });
    }
    let mut clean = free;
    clean.extend([
        run(&["sync"]),
        run(&["umount", "--recursive", HOME]),
        run(&["umount", "--recursive", TARGET]),
        run(&["umount", TOP]),
    ]);
    if cfg.disk.passphrase().is_some() {
        clean.push(run(&["cryptsetup", "close", "cryptroot"]));
    }
    steps.push(Step { title: "Kończenie".into(), weight: 5, actions: clean });
    Ok(steps)
}

/// Po przerwanej instalacji zwalnia dysk, żeby dało się spróbować ponownie.
/// Każde polecenie może się nie udać (np. nic jeszcze nie było zamontowane).
pub fn cleanup() -> Vec<Vec<&'static str>> {
    vec![
        vec!["umount", "/var/tmp"],
        vec!["umount", "--recursive", STORAGE],
        vec!["umount", "--recursive", HOME],
        vec!["umount", "--recursive", TARGET],
        vec!["umount", TOP],
        vec!["cryptsetup", "close", "cryptroot"],
    ]
}

/// Opis akcji do logu i trybu „na sucho” (bez sekretów).
pub fn describe(a: &Action) -> String {
    match a {
        Action::Run { argv, stdin } => {
            let secret = if stdin.is_some() { "  <<< (sekret)" } else { "" };
            format!("$ {}{secret}", argv.join(" "))
        }
        Action::MkDir(p) => format!("mkdir -p {p}"),
        Action::Write { path, .. } => format!("zapis {path}"),
        Action::Symlink { target, link } => format!("ln -sfn {target} {link}"),
        Action::EnsureGroup { group, .. } => format!("grupa {group} w /etc/group"),
        Action::SetPassword { user, .. } => format!("hasło użytkownika {user} (ukryte)"),
        Action::PreferShell { user, shell, .. } => format!("powłoka {shell} dla {user}, jeśli jest w obrazie"),
        Action::CopyNetworks { to } => format!("kopia profili sieci do {to}"),
        Action::Stash { transfer } => format!(
            "kopia {} MB plików na {}",
            transfer.megabytes(),
            transfer.stash.as_ref().map_or("?", |s| s.partition.as_str())
        ),
        Action::Restore { transfer, home, locale, .. } => format!(
            "przeniesienie {} MB plików do {home} ({} i inne)",
            transfer.megabytes(),
            migrate::folder(migrate::Kind::Documents, locale)
        ),
    }
}

/// Partycje, których UUID trzeba odczytać po sformatowaniu: (nazwa, urządzenie).
pub fn uuid_sources(cfg: &InstallConfig) -> Vec<(&'static str, String)> {
    let (boot, root) = match &cfg.disk {
        Disk::Auto { device, .. } => (partition(device, 2), partition(device, 3)),
        Disk::Manual { boot, root, .. } => (boot.clone(), root.clone()),
    };
    let mut v = vec![("boot_uuid", boot)];
    if cfg.disk.passphrase().is_some() {
        v.push(("luks_uuid", root));
        v.push(("root_uuid", "/dev/mapper/cryptroot".into()));
    } else {
        v.push(("root_uuid", root));
    }
    if let Disk::Manual { home: Some(h), .. } = &cfg.disk {
        v.push(("home_uuid", h.device.clone()));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{HomePartition, sample};

    fn text(cfg: &InstallConfig) -> String {
        let steps = build(&Catalog::builtin(), cfg, &Options { source_image: None }).unwrap();
        steps.iter().flat_map(|s| &s.actions).map(describe).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn auto_plan_wipes_only_chosen_disk_and_hides_secrets() {
        let mut cfg = sample();
        cfg.disk = Disk::Auto { device: "/dev/nvme0n1".into(), passphrase: Some("sekret-luks".into()), swap_gb: 0 };
        let t = text(&cfg);
        assert!(t.contains("wipefs --all --force /dev/nvme0n1\n"));
        assert!(t.contains("/dev/nvme0n1p3"));
        assert!(t.contains("rd.luks.name={luks_uuid}=cryptroot"));
        assert!(!t.contains("sekret-luks") && !t.contains("tajne-haslo"));
        assert!(!t.contains("swap"));
    }

    #[test]
    fn mount_extra_has_at_most_four_fields() {
        let t = text(&sample());
        let values: Vec<&str> = t.split_whitespace().filter_map(|a| a.strip_prefix("systemd.mount-extra=")).collect();
        assert!(!values.is_empty());
        for v in values {
            assert!(v.split(':').count() <= 4, "systemd odrzuci: {v}");
        }
    }

    #[test]
    fn keyboard_reaches_the_disk_password_prompt_and_stays_latin() {
        let mut cfg = sample();
        cfg.keyboard = "de".into();
        assert!(!text(&cfg).contains("vconsole.keymap"), "bez szyfrowania zostaje vconsole.conf");
        cfg.disk = Disk::Auto { device: "/dev/vda".into(), passphrase: Some("tajne-haslo".into()), swap_gb: 0 };
        assert!(text(&cfg).contains("vconsole.keymap=de"));
        cfg.keyboard = "ua".into();
        assert!(text(&cfg).contains("vconsole.keymap=us"));
        assert!(text(&cfg).contains("xkb_layout = \"us,ua\""));
    }

    #[test]
    fn a_kept_home_directory_gets_the_defaults_inside_it() {
        assert!(text(&sample()).contains("cp -a --update=none {deploy}/etc/skel/. /run/crystalos/home/ola"));
    }

    #[test]
    fn files_are_saved_before_wiping_and_restored_after() {
        use crate::migrate::{Item, Kind, Target};
        let item = |partition: &str, disk: &str| Item {
            kind: Kind::Documents, name: "Ola".into(), sub: String::new(), partition: partition.into(), disk: disk.into(),
            fs: "ntfs".into(), paths: vec![], exclude: vec![], files: 1, bytes: 1, largest: 1, cloud: 0,
        };
        let mut cfg = sample();
        cfg.transfer = Some(Transfer {
            items: vec![item("/dev/vda3", "/dev/vda"), item("/dev/vdb1", "/dev/vdb")],
            stash: Some(Target { partition: "/dev/sdc1".into(), disk: "/dev/sdc".into(), fs: "exfat".into(), label: String::new(), free_mb: 100, usb: true }),
        });
        let t = text(&cfg);
        let (stash, wipe, restore) = (t.find("plików na /dev/sdc1").unwrap(), t.find("wipefs").unwrap(), t.find("przeniesienie").unwrap());
        assert!(stash < wipe && wipe < restore);
        assert!(t.find("subvolume delete").unwrap() < restore);
        cfg.transfer.as_mut().unwrap().items.remove(0);
        assert!(!text(&cfg).contains("plików na /dev/sdc1"), "drugi dysk zostaje, więc bez kopii na USB");
    }

    #[test]
    fn manual_plan_never_repartitions() {
        let mut cfg = sample();
        cfg.disk = Disk::Manual {
            efi: "/dev/sda1".into(),
            format_efi: false,
            boot: "/dev/sda5".into(),
            root: "/dev/sda6".into(),
            home: Some(HomePartition { device: "/dev/sda7".into(), filesystem: "ext4".into(), format: false }),
            passphrase: None,
            swap_gb: 2,
        };
        let t = text(&cfg);
        assert!(!t.contains("wipefs") && !t.contains("sgdisk"));
        assert!(!t.contains("mkfs.vfat"), "istniejące EFI zostaje (dual boot)");
        assert!(!t.contains("mkfs.ext4 -F /dev/sda7"));
        assert!(t.contains("{home_uuid}:/var/home:ext4"));
    }

    #[test]
    fn embedded_image_is_copied_under_the_registry_name() {
        let cfg = sample();
        let opts = Options { source_image: Some("oci:/usr/share/crystalos/system:crystalde".into()) };
        let all: String = build(&Catalog::builtin(), &cfg, &opts).unwrap().iter().flat_map(|s| &s.actions).map(describe).collect::<Vec<_>>().join("\n");
        assert!(all.contains(&format!("skopeo copy oci:/usr/share/crystalos/system:crystalde containers-storage:{}", cfg.image_ref())));
        assert!(!all.contains("podman pull"));
    }
}
