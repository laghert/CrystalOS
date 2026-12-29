//! Uprzywilejowany wykonawca planu instalacji.
//! Czyta konfigurację JSON ze stdin i wypisuje postęp jako linie JSON.
//! Bez `--execute` niczego nie zmienia („na sucho”).

mod files;

use crystalos_core::catalog::Catalog;
use crystalos_core::config::{Disk, InstallConfig};
use crystalos_core::plan::{self, Action};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

fn emit(v: serde_json::Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

fn log(line: impl AsRef<str>) {
    emit(serde_json::json!({ "type": "log", "line": line.as_ref() }));
}

fn main() {
    if let Err(e) = real_main() {
        emit(serde_json::json!({ "type": "error", "message": e }));
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), String> {
    let mut execute = false;
    let mut source_image = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--execute" => execute = true,
            // Tylko czyta: co da się przenieść z innych systemów na tym komputerze.
            "--scan" => {
                require_root()?;
                let found = files::scan()?;
                emit(serde_json::json!({ "type": "scan", "scan": found }));
                return Ok(());
            }
            "--source-image" => source_image = Some(args.next().ok_or("--source-image wymaga wartości")?),
            "--help" => {
                println!("Użycie: crystal-install-backend [--execute] [--source-image REF] < config.json\n       crystal-install-backend --scan");
                return Ok(());
            }
            other => return Err(format!("nieznana opcja: {other}")),
        }
    }
    let mut json = String::new();
    std::io::stdin().read_to_string(&mut json).map_err(|e| e.to_string())?;
    let cfg: InstallConfig = serde_json::from_str(&json).map_err(|e| format!("błędna konfiguracja: {e}"))?;
    let source_image = source_image.or_else(|| embedded_image(Path::new(EMBEDDED), &cfg.image_tag()));
    let steps = plan::build(&Catalog::builtin(), &cfg, &plan::Options { source_image })?;

    if execute {
        require_root()?;
        cleanup(); // resztki po poprzedniej, przerwanej próbie
        preflight(&cfg)?;
    }

    let total: u32 = steps.iter().map(|s| s.weight).sum();
    let mut done = 0;
    let mut vars: HashMap<&str, String> = HashMap::new();
    for (i, step) in steps.iter().enumerate() {
        emit(serde_json::json!({
            "type": "step", "index": i + 1, "total": steps.len(),
            "title": step.title, "fraction": f64::from(done) / f64::from(total),
        }));
        for action in &step.actions {
            log(plan::describe(action));
            // Pobieranie i instalowanie to prawie cały czas, więc pasek rośnie razem z zajętym miejscem.
            let _progress = (execute && fills_disk(action)).then(|| {
                let expected = estimate_image_mb(&cfg);
                Progress::watch(step.title.clone(), expected, (f64::from(done), f64::from(step.weight), f64::from(total)))
            });
            let mut progress = |part: f64| {
                emit(serde_json::json!({
                    "type": "step", "title": step.title,
                    "fraction": (f64::from(done) + f64::from(step.weight) * part) / f64::from(total),
                }));
            };
            if execute && let Err(e) = run_action(action, &cfg, &mut vars, &mut progress) {
                cleanup();
                return Err(e);
            }
        }
        done += step.weight;
    }
    emit(serde_json::json!({ "type": "done", "dry_run": !execute }));
    Ok(())
}

/// Katalog OCI z obrazami systemu na płycie, jeśli ISO je ze sobą niesie.
const EMBEDDED: &str = "/usr/share/crystalos/system";

/// Obraz z płyty dla tego wariantu; `None`: trzeba go pobrać z rejestru.
fn embedded_image(dir: &Path, tag: &str) -> Option<String> {
    let index: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("index.json")).ok()?).ok()?;
    let found = index["manifests"]
        .as_array()?
        .iter()
        .any(|m| m["annotations"]["org.opencontainers.image.ref.name"] == tag);
    found.then(|| format!("oci:{}:{tag}", dir.display()))
}

/// Pobranie obrazu i `bootc install`: oba zapisują na dysk mniej więcej cały system.
fn fills_disk(a: &Action) -> bool {
    matches!(a, Action::Run { argv, .. } if argv.first().is_some_and(|c| c == "podman") && argv.get(1).is_some_and(|c| c == "pull" || c == "run"))
        || matches!(a, Action::Run { argv, .. } if argv.first().is_some_and(|c| c == "skopeo"))
}

/// Rozmiar rozpakowanego obrazu bez aplikacji, które pobierają się dopiero po instalacji.
fn estimate_image_mb(cfg: &InstallConfig) -> f64 {
    let mut image = cfg.clone();
    image.apps.clear();
    image.compat.clear();
    crystalos_core::size::estimate(&Catalog::builtin(), &image).disk as f64
}

/// Co 2 s podaje postęp pobierania; kończy się razem z poleceniem.
struct Progress(Arc<AtomicBool>);

impl Progress {
    fn watch(title: String, expected_mb: f64, (done, weight, total): (f64, f64, f64)) -> Progress {
        let running = Arc::new(AtomicBool::new(true));
        let flag = running.clone();
        std::thread::spawn(move || {
            let before = used_mb("/var/lib/containers").unwrap_or(0.0);
            while flag.load(Ordering::Relaxed) {
                if let Some(mb) = used_mb("/var/lib/containers") {
                    let part = ((mb - before) / expected_mb).clamp(0.0, 0.98);
                    emit(serde_json::json!({
                        "type": "step", "title": title,
                        "fraction": (done + weight * part) / total,
                    }));
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        });
        Progress(running)
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

fn used_mb(path: &str) -> Option<f64> {
    let out = Command::new("df").args(["-BM", "--output=used", path]).output().ok()?;
    String::from_utf8_lossy(&out.stdout).lines().nth(1)?.trim().trim_end_matches('M').parse().ok()
}

/// Ostatnie zabezpieczenia przed skasowaniem czegokolwiek.
fn require_root() -> Result<(), String> {
    let uid = Command::new("id").arg("-u").output().map_err(|e| e.to_string())?;
    if String::from_utf8_lossy(&uid.stdout).trim() != "0" {
        return Err("instalacja wymaga uprawnień root".into());
    }
    Ok(())
}

fn cleanup() {
    // Bez naszego katalogu nic nie montowaliśmy, więc nie odmontowujemy cudzych rzeczy.
    if !Path::new("/run/crystalos").is_dir() {
        return;
    }
    for argv in plan::cleanup() {
        let _ = Command::new(argv[0]).args(&argv[1..]).output();
    }
}

fn preflight(cfg: &InstallConfig) -> Result<(), String> {
    let devices: Vec<&String> = match &cfg.disk {
        Disk::Auto { device, .. } => vec![device],
        Disk::Manual { efi, boot, root, home, .. } => {
            let mut v = vec![efi, boot, root];
            v.extend(home.as_ref().map(|h| &h.device));
            v
        }
    };
    for d in devices {
        if !Path::new(d).exists() {
            return Err(format!("brak urządzenia {d}"));
        }
        let out = Command::new("lsblk")
            .args(["-nro", "MOUNTPOINTS", d])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() || !String::from_utf8_lossy(&out.stdout).trim().is_empty() {
            return Err(format!("{d} jest w użyciu (zamontowany), przerywam"));
        }
    }
    // Bez UEFI GRUB potrzebuje na dysku z GPT własnej małej partycji. Automatyczny podział ją
    // tworzy, przy ręcznym musi już być.
    if !Path::new("/sys/firmware/efi").exists()
        && let Disk::Manual { boot, .. } = &cfg.disk
        && !disk_has_bios_boot(boot)?
    {
        return Err(
            "Ten komputer uruchamia się w trybie BIOS: na dysku z /boot potrzebna jest partycja \
             „BIOS boot” (1 MB) albo wybierz automatyczny podział"
                .into(),
        );
    }
    if let Some(transfer) = &cfg.transfer {
        files::check(transfer)?;
        if let Disk::Auto { device, swap_gb, .. } = &cfg.disk {
            let have: u64 = lsblk(&["-bdno", "SIZE", device])?.trim().parse::<u64>().unwrap_or(0) >> 20;
            let need = crystalos_core::size::estimate(&Catalog::builtin(), cfg).required_disk_mb(*swap_gb) + transfer.megabytes();
            if have < need {
                return Err(format!("na dysku {device} nie zmieszczą się system i Twoje pliki ({need} MB)"));
            }
        }
    }
    Ok(())
}

/// GUID typu partycji „BIOS boot”.
const BIOS_BOOT: &str = "21686148-6449-6e6f-744e-656564454649";

fn lsblk(args: &[&str]) -> Result<String, String> {
    let out = Command::new("lsblk").args(args).output().map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn disk_has_bios_boot(partition: &str) -> Result<bool, String> {
    let disk = lsblk(&["-ndo", "PKNAME", partition])?;
    let disk = format!("/dev/{}", disk.trim());
    Ok(lsblk(&["-nro", "PARTTYPE", &disk])?.lines().any(|t| t.trim().eq_ignore_ascii_case(BIOS_BOOT)))
}

fn expand(s: &str, vars: &mut HashMap<&str, String>, cfg: &InstallConfig) -> Result<String, String> {
    let mut s = s.to_string();
    if s.contains("{deploy}") {
        if !vars.contains_key("deploy") {
            vars.insert("deploy", find_deploy()?);
        }
        s = s.replace("{deploy}", &vars["deploy"]);
    }
    if s.contains("{policy}") {
        let dir = format!("{}/etc/selinux/targeted/policy", find_deploy()?);
        let policy = std::fs::read_dir(&dir)
            .map_err(|e| format!("{dir}: {e}"))?
            .flatten()
            .find(|f| f.file_name().to_string_lossy().starts_with("policy."))
            .ok_or(format!("brak polityki SELinux w {dir}"))?;
        s = s.replace("{policy}", &policy.path().display().to_string());
    }
    for (name, device) in plan::uuid_sources(cfg) {
        let key = format!("{{{name}}}");
        if s.contains(&key) {
            if !vars.contains_key(name) {
                let out = Command::new("blkid")
                    .args(["-s", "UUID", "-o", "value", &device])
                    .output()
                    .map_err(|e| e.to_string())?;
                let uuid = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if uuid.is_empty() {
                    return Err(format!("nie można odczytać UUID z {device}"));
                }
                vars.insert(name, uuid);
            }
            s = s.replace(&key, &vars[name]);
        }
    }
    Ok(s)
}

fn find_deploy() -> Result<String, String> {
    let base = format!("{}/ostree/deploy", plan::TARGET);
    for state in std::fs::read_dir(&base).map_err(|e| format!("{base}: {e}"))?.flatten() {
        let Ok(deploys) = std::fs::read_dir(state.path().join("deploy")) else { continue };
        for d in deploys.flatten() {
            if d.path().is_dir() {
                return Ok(d.path().display().to_string());
            }
        }
    }
    Err("nie znaleziono zainstalowanego systemu w ostree".into())
}

fn command(argv: &[String], stdin: Option<&str>) -> Result<(), String> {
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .env("TMPDIR", if Path::new("/var/lib/containers/tmp").is_dir() { "/var/lib/containers/tmp" } else { "/var/tmp" })
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", argv[0]))?;
    if let (Some(data), Some(mut pipe)) = (stdin, child.stdin.take()) {
        pipe.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    }
    let stderr = child.stderr.take().expect("piped");
    let errors = std::thread::spawn(move || {
        let mut last = String::new();
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            log(&line);
            if !line.trim().is_empty() {
                last = line;
            }
        }
        last
    });
    for line in BufReader::new(child.stdout.take().expect("piped")).lines().map_while(Result::ok) {
        log(line);
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let last = errors.join().unwrap_or_default();
    if status.success() { Ok(()) } else { Err(format!("{} zakończył się błędem ({status}): {last}", argv[0])) }
}

fn run_action(a: &Action, cfg: &InstallConfig, vars: &mut HashMap<&'static str, String>, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
    let mut x = |s: &str| expand(s, vars, cfg);
    let io = |p: &str, e: std::io::Error| format!("{p}: {e}");
    match a {
        Action::Run { argv, stdin } => {
            let argv = argv.iter().map(|s| x(s)).collect::<Result<Vec<_>, _>>()?;
            command(&argv, stdin.as_deref())
        }
        Action::MkDir(p) => std::fs::create_dir_all(p).map_err(|e| io(p, e)),
        Action::Write { path, content, mode } => {
            let path = x(path)?;
            if let Some(parent) = Path::new(&path).parent() {
                std::fs::create_dir_all(parent).map_err(|e| io(&path, e))?;
            }
            std::fs::write(&path, content).map_err(|e| io(&path, e))?;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(*mode)).map_err(|e| io(&path, e))
        }
        Action::Symlink { target, link } => {
            let link = x(link)?;
            let _ = std::fs::remove_file(&link);
            std::os::unix::fs::symlink(target, &link).map_err(|e| io(&link, e))
        }
        Action::EnsureGroup { root, group } => {
            let root = x(root)?;
            let prefix = format!("{group}:");
            let etc = format!("{root}/etc/group");
            let current = std::fs::read_to_string(&etc).map_err(|e| io(&etc, e))?;
            if current.lines().any(|l| l.starts_with(&prefix)) {
                return Ok(());
            }
            let lib = std::fs::read_to_string(format!("{root}/usr/lib/group")).unwrap_or_default();
            let line = lib.lines().find(|l| l.starts_with(&prefix)).ok_or(format!("brak grupy {group}"))?;
            std::fs::write(&etc, format!("{}\n{line}\n", current.trim_end())).map_err(|e| io(&etc, e))
        }
        Action::SetPassword { root, user, password } => {
            let root = x(root)?;
            let mut child = Command::new("openssl")
                .args(["passwd", "-6", "-stdin"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .map_err(|e| format!("openssl: {e}"))?;
            child.stdin.take().expect("piped").write_all(password.as_bytes()).map_err(|e| e.to_string())?;
            let out = child.wait_with_output().map_err(|e| e.to_string())?;
            let hash = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !out.status.success() || !hash.starts_with("$6$") {
                return Err("nie udało się zaszyfrować hasła".into());
            }
            let argv: Vec<String> = ["chpasswd", "--root", &root, "--encrypted"].iter().map(|s| s.to_string()).collect();
            command(&argv, Some(&format!("{user}:{hash}\n")))
        }
        Action::PreferShell { root, user, shell } => {
            let root = x(root)?;
            if !Path::new(&format!("{root}{shell}")).exists() {
                log(format!("obraz nie ma {shell}, zostaje /bin/bash"));
                return Ok(());
            }
            let argv = ["usermod", "--root", &root, "--shell", shell, user].map(String::from);
            command(&argv, None)
        }
        Action::CopyNetworks { to } => {
            let to = x(to)?;
            let from = "/etc/NetworkManager/system-connections";
            let Ok(entries) = std::fs::read_dir(from) else { return Ok(()) };
            std::fs::create_dir_all(&to).map_err(|e| io(&to, e))?;
            for f in entries.flatten() {
                let dst = Path::new(&to).join(f.file_name());
                std::fs::copy(f.path(), &dst).map_err(|e| io(from, e))?;
                std::fs::set_permissions(&dst, std::fs::Permissions::from_mode(0o600)).map_err(|e| io(from, e))?;
            }
            Ok(())
        }
        Action::Stash { transfer } => files::stash(transfer, progress),
        Action::Restore { transfer, disk, home, locale } => files::restore(transfer, disk, home, locale, progress),
    }
}
