//! Pełnoekranowy instalator CrystalOS.
//! Domyślnie działa „na sucho”; prawdziwą instalację włącza dopiero `--live` (w ISO).

mod pages;
mod system;

use adw::prelude::*;

fn main() -> gtk::glib::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let live = args.iter().any(|a| a == "--live");
    let app = adw::Application::builder().application_id("dev.crystalos.Installer").build();
    app.connect_startup(|_| crystalos_ui::theme::install(true));
    app.connect_activate(move |app| pages::build(app, live));
    app.run_with_args::<String>(&[])
}
