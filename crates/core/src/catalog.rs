use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Deserialize)]
pub struct Catalog {
    pub base: Base,
    pub desktop: Vec<Desktop>,
    pub driver: BTreeMap<String, Driver>,
    pub compat: Vec<Compat>,
    pub app: Vec<App>,
}

#[derive(Debug, Deserialize)]
pub struct Base {
    pub download: u64,
    pub disk: u64,
}

#[derive(Debug, Deserialize)]
pub struct Desktop {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub download: u64,
    pub disk: u64,
    pub display_manager: String,
}

#[derive(Debug, Deserialize)]
pub struct Driver {
    pub name: String,
    pub download: u64,
    pub disk: u64,
}

#[derive(Debug, Deserialize)]
pub struct Compat {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub warning: Option<String>,
    pub download: u64,
    pub disk: u64,
}

#[derive(Debug, Deserialize)]
pub struct App {
    pub id: String,
    pub name: String,
    pub category: String,
    pub flatpak: Option<String>,
    pub appimage: Option<String>,
    pub download: u64,
    pub disk: u64,
    pub note: Option<String>,
    #[serde(default)]
    pub alternatives: Vec<String>,
    #[serde(default)]
    pub recommended: bool,
}

impl Catalog {
    /// Katalog wbudowany w binarkę, więc instalator działa bez plików obok.
    pub fn builtin() -> Catalog {
        toml::from_str(include_str!("../../../data/catalog.toml"))
            .expect("wbudowany katalog jest poprawny (sprawdzane testem)")
    }

    pub fn desktop(&self, id: &str) -> Option<&Desktop> {
        self.desktop.iter().find(|d| d.id == id)
    }

    pub fn compat(&self, id: &str) -> Option<&Compat> {
        self.compat.iter().find(|c| c.id == id)
    }

    pub fn app(&self, id: &str) -> Option<&App> {
        self.app.iter().find(|a| a.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_catalog_is_consistent() {
        let c = Catalog::builtin();
        assert_eq!(c.desktop[0].id, "crystalde", "domyślne DE musi być pierwsze");
        for app in &c.app {
            assert!(app.flatpak.is_some() != app.appimage.is_some(), "{}: jedno źródło", app.id);
            for alt in &app.alternatives {
                assert!(c.app(alt).is_some(), "{}: nieznana alternatywa {alt}", app.id);
            }
        }
        assert!(c.driver.contains_key("nvidia"));
        assert!(c.app("lmusic").is_none_or(|a| !a.recommended));
    }
}
