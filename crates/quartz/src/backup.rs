//! Wykrywanie dysków zewnętrznych i kopia zapasowa katalogu domowego.
//! Bez GTK i bez uprawnień roota.

use crate::diagnostics::disk_usage;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drive {
    pub name: String,
    pub path: PathBuf,
    pub avail_bytes: u64,
    pub total_bytes: u64,
}

/// Szuka zamontowanych nośników zewnętrznych w `/run/media/<user>` i `/media/<user>`.
pub fn external_drives() -> Vec<Drive> {
    let mut roots = Vec::new();
    if let Some(user) = std::env::var_os("USER") {
        roots.push(PathBuf::from("/run/media").join(&user));
        roots.push(PathBuf::from("/media").join(&user));
    }
    let mut drives = Vec::new();
    for root in roots {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let (avail_bytes, total_bytes) = disk_usage(&path)
                .map_or((0, 0), |d| (d.avail_bytes, d.total_bytes));
            drives.push(Drive {
                name,
                path,
                avail_bytes,
                total_bytes,
            });
        }
    }
    drives.sort_by(|a, b| a.name.cmp(&b.name));
    drives
}

/// Zwykłe foldery użytkownika warte skopiowania na dysk zewnętrzny.
pub fn user_folders(home: &Path) -> Vec<PathBuf> {
    const CANDIDATES: [&str; 8] = [
        "Dokumenty",
        "Documents",
        "Obrazy",
        "Pictures",
        "Muzyka",
        "Music",
        "Wideo",
        "Videos",
    ];
    let mut found = Vec::new();
    for name in CANDIDATES {
        let path = home.join(name);
        if path.is_dir() {
            found.push(path);
        }
    }
    found
}

/// Przygotowuje docelowy katalog kopii na wybranym nośniku (bez nadpisywania starych kopii).
pub fn backup_target(drive_path: &Path, stamp: &str) -> PathBuf {
    let mut candidate = drive_path.join(format!("Kopia-CrystalOS-{stamp}"));
    let mut n = 1;
    while candidate.exists() {
        n += 1;
        candidate = drive_path.join(format!("Kopia-CrystalOS-{stamp}-{n}"));
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_existing_user_folders_only() {
        let dir = std::env::temp_dir().join(format!("quartz-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Dokumenty")).unwrap();
        std::fs::create_dir_all(dir.join("Obrazy")).unwrap();
        let found = user_folders(&dir);
        assert_eq!(found.len(), 2);
        assert!(found.iter().any(|p| p.ends_with("Dokumenty")));
        assert!(found.iter().any(|p| p.ends_with("Obrazy")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn backup_target_never_collides() {
        let dir = std::env::temp_dir().join(format!("quartz-backup-target-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = backup_target(&dir, "2026-12-31");
        assert!(first.ends_with("Kopia-CrystalOS-2026-12-31"));
        std::fs::create_dir_all(&first).unwrap();
        let second = backup_target(&dir, "2026-12-31");
        assert!(second.ends_with("Kopia-CrystalOS-2026-12-31-2"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
