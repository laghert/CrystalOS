//! Pełnoekranowy instalator CrystalOS.
//! Domyślnie działa „na sucho”; prawdziwą instalację włącza dopiero `--live` (w ISO).

mod bryla;
mod desktop;
mod gry;
mod i18n;
mod pages;
mod rysunki;
mod scena;
mod skala;
mod system;
mod theme;
mod ui;
mod widgets;
mod zywy;

use adw::prelude::*;

/// Dokłada do czcionek tego programu Nunito (Akwarium) i pikselową (Retro 98).
/// Przez pliki tymczasowe, bo Pango czyta czcionki z dysku.
fn load_fonts() {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let Some(map) = gtk::Label::new(None).pango_context().font_map() else { return };
    let fonts: [(&str, &[u8]); 3] = [("nunito", include_bytes!("../assets/font/Nunito.ttf")), ("pixel", include_bytes!("../assets/font/CrystalPixel.ttf")), ("pixel-bold", include_bytes!("../assets/font/CrystalPixelBold.ttf"))];
    for (name, bytes) in fonts {
        let path = dir.join(format!("crystal-installer-{name}.ttf"));
        let added = std::fs::write(&path, bytes)
            .map_err(|e| e.to_string())
            .and_then(|()| pango::prelude::FontMapExt::add_font_file(&map, &path).map_err(|e| e.to_string()));
        if let Err(e) = added {
            eprintln!("czcionka instalatora {name}: {e}");
        }
    }
}

fn main() -> gtk::glib::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let live = args.iter().any(|a| a == "--live");
    // W ISO jedna kopia; „na sucho” każde uruchomienie to nowe okno, inaczej wraca stare.
    let flags = if live { gtk::gio::ApplicationFlags::empty() } else { gtk::gio::ApplicationFlags::NON_UNIQUE };
    let app = adw::Application::builder().application_id("dev.crystalos.Installer").flags(flags).build();
    app.connect_startup(|_| {
        load_fonts();
        crystalos_ui::theme::install(true);
        if let Some(display) = gtk::gdk::Display::default() {
            calcite::style::install(&display);
            let provider = gtk::CssProvider::new();
            provider.load_from_string(concat!(include_str!("css/base.css"), include_str!("css/crystal.css"), include_str!("css/aqua.css"), include_str!("css/win9x.css"), include_str!("css/xp.css")));
            gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
        }
    });
    app.connect_activate(move |app| ui::build(app, live));
    app.run_with_args::<String>(&[])
}
