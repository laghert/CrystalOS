//! Montowanie dysków dla przenoszenia plików. Źródła zawsze tylko do odczytu.

use crate::{emit, log, lsblk};
use crystalos_core::config::{Disk, validate_device};
use crystalos_core::migrate::{self, Item, Report, Scan, Target, Transfer, Volume};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Typy partycji, na których nie ma czego szukać: EFI i odzyskiwanie Windowsa.
const SKIP_PARTTYPES: [&str; 2] = ["c12a7328-f81f-11d2-ba4b-00a0c93ec93b", "de94bba4-06d1-4d40-a16a-bfd50179d6ac"];

/// Katalog kopii na dysku USB.
const STASH_DIR: &str = "CrystalOS-kopia";

fn base() -> PathBuf {
    PathBuf::from(format!("/run/crystalos-files/{}", std::process::id()))
}

/// Zamontowana partycja; odmontowuje się sama.
pub struct Mount(pub PathBuf);

impl Mount {
    pub fn new(partition: &str, fs: &str, write: bool) -> Result<Mount, String> {
        validate_device(partition)?;
        let dir = base().join(partition.trim_start_matches("/dev/"));
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut options = String::from(if write { "rw" } else { "ro" });
        options.push_str(",nosuid,nodev,noexec");
        // Bez tego samo zamontowanie ext4 albo XFS odtwarza dziennik, czyli zapisuje na dysk.
        match fs {
            "ext4" if !write => options.push_str(",noload"),
            "xfs" if !write => options.push_str(",norecovery,nouuid"),
            // Cały btrfs ze wszystkimi subwolumenami, a nie tylko ten domyślny.
            "btrfs" => options.push_str(",subvolid=5"),
            _ => {}
        }
        let kind = if fs == "ntfs" { "ntfs-3g" } else { fs };
        let out = Command::new("mount")
            .args(["-t", kind, "-o", &options, partition])
            .arg(&dir)
            .output()
            .map_err(|e| format!("mount: {e}"))?;
        if !out.status.success() {
            return Err(format!("nie można otworzyć {partition}: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(Mount(dir))
    }
}

impl Drop for Mount {
    fn drop(&mut self) {
        if !Command::new("umount").arg(&self.0).status().is_ok_and(|s| s.success()) {
            let _ = Command::new("umount").arg("-l").arg(&self.0).status();
        }
        let _ = std::fs::remove_dir(&self.0);
    }
}

fn free_mb(path: &Path) -> Option<u64> {
    let out = Command::new("df").args(["-B1M", "--output=avail"]).arg(path).output().ok()?;
    String::from_utf8_lossy(&out.stdout).lines().nth(1)?.trim().parse().ok()
}

struct Part {
    path: String,
    disk: String,
    fs: String,
    label: String,
    parttype: String,
    size: u64,
    usb: bool,
}

fn busy(v: &serde_json::Value) -> bool {
    v["mountpoints"].as_array().is_some_and(|m| m.iter().any(|p| p.is_string()))
        || v["fstype"].as_str() == Some("iso9660")
        || v["children"].as_array().is_some_and(|c| c.iter().any(busy))
}

/// Partycje z dysków, które nie są nośnikiem instalatora i nie są w użyciu.
fn parts(json: &str) -> Vec<Part> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let mut out = Vec::new();
    for disk in v["blockdevices"].as_array().into_iter().flatten().filter(|d| !busy(d)) {
        let text = |v: &serde_json::Value, key: &str| v[key].as_str().unwrap_or_default().to_string();
        // Dysk bez tablicy partycji (bywa na pendrive’ach) sam ma system plików.
        let children: Vec<&serde_json::Value> = disk["children"].as_array().map_or_else(|| vec![disk], |c| c.iter().collect());
        for p in children {
            out.push(Part {
                path: text(p, "path"),
                disk: text(disk, "path"),
                fs: text(p, "fstype"),
                label: text(p, "label"),
                parttype: text(p, "parttype").to_lowercase(),
                size: p["size"].as_u64().unwrap_or(0),
                usb: disk["tran"].as_str() == Some("usb"),
            });
        }
    }
    out
}

pub fn scan() -> Result<Scan, String> {
    let parts = parts(&lsblk(&["-J", "-b", "-o", "NAME,PATH,SIZE,TYPE,FSTYPE,LABEL,PARTTYPE,MOUNTPOINTS,TRAN"])?);
    let mut result = Scan::default();
    let mut mounts = Vec::new();
    let mut volumes = Vec::new();
    for p in parts {
        // Zaszyfrowane i LVM: widać, że coś tam jest, ale bez hasła i składania woluminów nie czytamy.
        if ["BitLocker", "crypto_LUKS", "LVM2_member"].contains(&p.fs.as_str()) {
            result.locked.push(p.path);
            continue;
        }
        if !["ntfs", "exfat", "vfat", "ext4", "btrfs", "xfs"].contains(&p.fs.as_str()) || SKIP_PARTTYPES.contains(&p.parttype.as_str()) {
            continue;
        }
        let mount = match Mount::new(&p.path, &p.fs, false) {
            Ok(m) => m,
            Err(e) => {
                log(e);
                continue;
            }
        };
        if let Some(free) = free_mb(&mount.0) {
            result.targets.push(Target { partition: p.path.clone(), disk: p.disk.clone(), fs: p.fs.clone(), label: p.label.clone(), free_mb: free, usb: p.usb });
        }
        // Małe FAT to rozruch.
        if p.fs != "vfat" || p.size > 2 << 30 {
            volumes.push(Volume { root: mount.0.clone(), partition: p.path, disk: p.disk, fs: p.fs, label: p.label });
            mounts.push(mount);
        }
    }
    result.items = migrate::scan(&volumes);
    drop(mounts);
    result.targets.sort_by_key(|t| (!t.usb, std::cmp::Reverse(t.free_mb)));
    Ok(result)
}

/// Przed kasowaniem: czy dyski z listy są naprawdę tymi, za które się podają.
pub fn check(transfer: &Transfer) -> Result<(), String> {
    let claims = transfer
        .items
        .iter()
        .map(|i| (&i.partition, &i.disk))
        .chain(transfer.stash.iter().map(|s| (&s.partition, &s.disk)));
    for (partition, disk) in claims {
        let parent = lsblk(&["-ndo", "PKNAME", partition])?;
        let real = if parent.trim().is_empty() { partition.clone() } else { format!("/dev/{}", parent.trim()) };
        if &real != disk {
            return Err(format!("{partition} nie leży na dysku {disk}, przerywam"));
        }
    }
    Ok(())
}

/// Otwiera każdą partycję źródłową raz.
struct Sources(Vec<(String, Mount)>);

impl Sources {
    fn get(&mut self, item: &Item) -> Result<PathBuf, String> {
        if let Some((_, m)) = self.0.iter().find(|(p, _)| p == &item.partition) {
            return Ok(m.0.clone());
        }
        let mount = Mount::new(&item.partition, &item.fs, false)?;
        let path = mount.0.clone();
        self.0.push((item.partition.clone(), mount));
        Ok(path)
    }
}

/// Podaje postęp co kilkadziesiąt megabajtów.
struct Meter<'a> {
    done: u64,
    shown: u64,
    total: u64,
    progress: &'a mut dyn FnMut(f64),
}

impl Meter<'_> {
    fn add(&mut self, n: u64) {
        self.done += n;
        if self.done - self.shown >= 32 << 20 {
            self.shown = self.done;
            (self.progress)((self.done as f64 / self.total.max(1) as f64).min(0.99));
        }
    }
}

fn warn(message: String) {
    emit(serde_json::json!({ "type": "warning", "message": message }));
}

/// Miejsce pozycji w kopii na USB: numer, żeby dwie o tej samej nazwie się nie zmieszały.
fn slot(dir: &Path, n: usize, item: &Item) -> PathBuf {
    let name: String = item.name.chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { '_' }).collect();
    dir.join(format!("{n:03} {:?} {}", item.kind, name.trim()))
}

fn stash_name(items: &[Item]) -> String {
    // Stała dla tej samej listy, więc kopia i przywracanie trafiają w to samo miejsce.
    let bytes: u64 = items.iter().map(|i| i.bytes).sum();
    format!("{STASH_DIR}-{}-{bytes}", items.len())
}

fn sync_and_forget() {
    let _ = Command::new("sync").status();
    // Sprawdzanie ma czytać z dysku, a nie z pamięci, w której kopia właśnie leżała.
    let _ = std::fs::write("/proc/sys/vm/drop_caches", "3");
}

pub fn stash(transfer: &Transfer, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
    let target = transfer.stash.as_ref().ok_or("brak dysku na kopię")?;
    let usb = Mount::new(&target.partition, &target.fs, true)?;
    let need = transfer.megabytes() + 256;
    let free = free_mb(&usb.0).unwrap_or(0);
    if free < need {
        return Err(format!("na dysku USB jest {free} MB wolnego, potrzeba {need} MB"));
    }
    let dir = usb.0.join(stash_name(&transfer.items));
    std::fs::create_dir_all(&dir).map_err(|e| format!("nie można pisać na dysku USB: {e}"))?;
    let total = transfer.items.iter().map(|i| i.bytes).sum::<u64>() * 2;
    let mut meter = Meter { done: 0, shown: 0, total, progress };
    let mut sources = Sources(Vec::new());
    let mut report = Report::default();
    for (n, item) in transfer.items.iter().enumerate() {
        let volume = sources.get(item)?;
        log(format!("kopiuję: {}", item.name));
        migrate::copy_item(item, &volume, &slot(&dir, n, item), &mut |b| meter.add(b), &mut report);
    }
    if report.failed.is_empty() {
        sync_and_forget();
        log("sprawdzam kopię");
        report.failed = migrate::verify(&report, &mut |b| meter.add(b));
    }
    if let Some(first) = report.failed.first() {
        for line in report.failed.iter().take(50) {
            log(line);
        }
        // FAT, exFAT i NTFS nie przyjmują części nazw, które w Linuksie są zwyczajne.
        let hint = if !migrate::linux_fs(&target.fs) && transfer.items.iter().any(|i| migrate::linux_fs(&i.fs)) { " Dla plików z Linuksa weź dysk na kopię w formacie ext4." } else { "" };
        return Err(format!("kopia się nie udała ({} plików), dysk nie został ruszony. Pierwszy: {first}{hint}", report.failed.len()));
    }
    sync_and_forget();
    Ok(())
}

/// System jest już zainstalowany, więc błędy tu są ostrzeżeniami, a kopia na USB zostaje.
pub fn restore(transfer: &Transfer, disk: &Disk, home: &str, locale: &str, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
    let home = Path::new(home);
    let total = transfer.items.iter().map(|i| i.bytes).sum();
    let mut meter = Meter { done: 0, shown: 0, total, progress };
    let mut sources = Sources(Vec::new());
    let mut report = Report::default();
    let stashed: Vec<Item> = transfer.stashed(disk).cloned().collect();
    let usb = match &transfer.stash {
        Some(t) if !stashed.is_empty() => Mount::new(&t.partition, &t.fs, false).map_err(&mut |e| {
            warn(format!("Nie można otworzyć dysku USB z kopią: {e}"));
        }),
        _ => Err(()),
    };
    for item in &transfer.items {
        let mut into = home.join(migrate::folder(item.kind, locale));
        if !item.sub.is_empty() {
            into.push(&item.sub);
        }
        log(format!("przenoszę: {}", item.name));
        if migrate::destroyed(disk, &item.partition, &item.disk) {
            let (Ok(usb), Some(n)) = (&usb, stashed.iter().position(|i| i == item)) else { continue };
            let from = slot(&usb.0.join(stash_name(&stashed)), n, item);
            let keep = migrate::linux_fs(&item.fs) && transfer.stash.as_ref().is_some_and(|s| migrate::linux_fs(&s.fs));
            migrate::copy_tree(&from, &into, &Default::default(), keep, &mut |b| meter.add(b), &mut report);
        } else {
            match sources.get(item) {
                Ok(volume) => migrate::copy_item(item, &volume, &into, &mut |b| meter.add(b), &mut report),
                Err(e) => warn(e),
            }
        }
    }
    let dirs = home.join(".config/user-dirs.dirs");
    if !dirs.exists() {
        let _ = std::fs::create_dir_all(home.join(".config"));
        std::fs::write(&dirs, migrate::user_dirs(locale)).map_err(|e| format!("{}: {e}", dirs.display()))?;
    }
    if !report.failed.is_empty() {
        for line in report.failed.iter().take(50) {
            log(line);
        }
        let copy = if stashed.is_empty() { "Oryginały są na starym dysku." } else { "Pełna kopia jest na dysku USB." };
        warn(format!("Nie przeniesiono {} plików. {copy}", report.failed.len()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn installer_medium_and_mounted_disks_are_left_alone() {
        let json = r#"{"blockdevices":[
            {"path":"/dev/sda","tran":"usb","children":[{"path":"/dev/sda1","fstype":"iso9660"},{"path":"/dev/sda2","fstype":"vfat"}]},
            {"path":"/dev/sdb","tran":"usb","fstype":"exfat","size":100},
            {"path":"/dev/sdc","children":[{"path":"/dev/sdc1","fstype":"ntfs","mountpoints":[null]}]}]}"#;
        let found: Vec<(String, bool)> = super::parts(json).into_iter().map(|p| (p.path, p.usb)).collect();
        assert_eq!(found, [("/dev/sdb".to_string(), true), ("/dev/sdc1".to_string(), false)]);
    }
}
