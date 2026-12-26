//! Pełnoekranowy instalator CrystalOS.
//! Domyślnie działa „na sucho”; prawdziwą instalację włącza dopiero `--live` (w ISO).

mod aksel;
mod klatki;
mod pages;
mod scena;
mod skala;
mod zywy;
mod system;

use adw::prelude::*;

/// Dokłada Nunito do czcionek tego programu (plik tymczasowy, bo Pango czyta z dysku).
fn load_font() {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let path = dir.join("crystal-installer-nunito.ttf");
    let map = gtk::Label::new(None).pango_context().font_map();
    let added = std::fs::write(&path, include_bytes!("../assets/font/Nunito.ttf"))
        .map_err(|e| e.to_string())
        .and_then(|()| map.ok_or("brak mapy czcionek".into()))
        .and_then(|map| pango::prelude::FontMapExt::add_font_file(&map, &path).map_err(|e| e.to_string()));
    if let Err(e) = added {
        eprintln!("czcionka instalatora: {e}");
    }
}

fn main() -> gtk::glib::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let live = args.iter().any(|a| a == "--live");
    let app = adw::Application::builder().application_id("dev.crystalos.Installer").build();
    app.connect_startup(|_| {
        load_font();
        crystalos_ui::theme::install(true);
        if let Some(display) = gtk::gdk::Display::default() {
            calcite::style::install(&display);
            let provider = gtk::CssProvider::new();
            provider.load_from_string(include_str!("style.css"));
            gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
        }
    });
    app.connect_activate(move |app| pages::build(app, live));
    app.run_with_args::<String>(&[])
}
