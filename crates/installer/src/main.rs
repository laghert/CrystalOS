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

fn main() -> gtk::glib::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let live = args.iter().any(|a| a == "--live");
    let app = adw::Application::builder().application_id("dev.crystalos.Installer").build();
    app.connect_startup(|_| {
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
