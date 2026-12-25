use crate::{catalog::Catalog, config::InstallConfig};

/// Rozmiary w MB (szacunkowe).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Size {
    pub download: u64,
    pub disk: u64,
}

impl Size {
    fn add(&mut self, download: u64, disk: u64) {
        self.download += download;
        self.disk += disk;
    }

    /// Miejsce potrzebne na dysku: system, druga wersja do aktualizacji, swap i zapas.
    pub fn required_disk_mb(&self, swap_gb: u32) -> u64 {
        self.disk + self.download + u64::from(swap_gb) * 1024 + 8 * 1024
    }
}

pub fn estimate(catalog: &Catalog, cfg: &InstallConfig) -> Size {
    let mut s = Size { download: catalog.base.download, disk: catalog.base.disk };
    if let Some(d) = catalog.desktop(&cfg.desktop) {
        s.add(d.download, d.disk);
    }
    if let Some(d) = catalog.driver.get("nvidia").filter(|_| cfg.nvidia) {
        s.add(d.download, d.disk);
    }
    for c in cfg.compat.iter().filter_map(|id| catalog.compat(id)) {
        s.add(c.download, c.disk);
    }
    for a in cfg.apps.iter().filter_map(|id| catalog.app(id)) {
        s.add(a.download, a.disk);
    }
    s
}

pub fn human(mb: u64) -> String {
    if mb < 1000 { format!("{mb} MB") } else { format!("{:.1} GB", mb as f64 / 1024.0).replace('.', ",") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::sample;

    #[test]
    fn selections_change_the_total() {
        let c = Catalog::builtin();
        let mut cfg = sample();
        let before = estimate(&c, &cfg);
        cfg.apps.push("spotify".into());
        cfg.nvidia = true;
        let after = estimate(&c, &cfg);
        assert_eq!(after.download - before.download, 180 + 600);
        assert_eq!(after.disk - before.disk, 420 + 1400);
        assert_eq!(human(512), "512 MB");
        assert_eq!(human(2048), "2,0 GB");
    }
}
