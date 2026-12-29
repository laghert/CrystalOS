//! Sterowniki i programy z innych systemów.

use super::*;

fn mb(download: u64, disk: u64) -> String {
    if download == 0 && disk == 0 {
        return tr("nic do pobrania").into();
    }
    trf("+{down} do pobrania, +{disk} na dysku", &[("down", &size(download)), ("disk", &size(disk))])
}

pub(super) fn toggle(list: &mut Vec<String>, id: &str, on: bool) {
    list.retain(|x| x != id);
    if on {
        list.push(id.into());
    }
}

/// Znaczek i kolor formatu programu z innego systemu.
fn format_of(id: &str) -> (&'static str, &'static str) {
    match id {
        "deb" => (".deb", "pink"),
        "rpm" => (".rpm", "orange"),
        "aur" => ("AUR", "blue"),
        "appimage" => ("App\nImage", "purple"),
        _ => (".exe", "teal"),
    }
}

pub(super) fn extras(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    let nvidia = ui.cfg.borrow().nvidia;

    // To, co działa bez żadnego wyboru.
    let (built, inside) = card(tr("Już w systemie, nic nie musisz robić"), "object-select-symbolic", "green");
    inside.add_css_class("c-pad");
    let chips = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(8).row_spacing(6).max_children_per_line(4).min_children_per_line(4).homogeneous(true).build();
    for (icon, text) in [("network-wireless-symbolic", tr("Wi-Fi i Broadcom")), ("video-x-generic-symbolic", tr("Kodeki")), ("video-display-symbolic", tr("AMD i Intel")), ("software-update-available-symbolic", tr("Aktualizacje"))] {
        let chip = row(8);
        chip.add_css_class("c-chip");
        chip.append(&gtk::Image::from_icon_name(icon));
        chip.append(&label(text, "c-note"));
        chips.append(&gtk::FlowBoxChild::builder().child(&chip).focusable(false).build());
    }
    inside.append(&chips);
    body.append(&built);

    if let Some(drv) = ui.catalog.driver.get("nvidia") {
        let note = if nvidia {
            trf("Wykryto kartę NVIDIA, więc zaznaczone. {size}", &[("size", &mb(drv.download, drv.disk))])
        } else {
            trf("Nie wykryto karty GTX 16xx ani RTX. Zaznacz tylko, jeśli ją masz. {size}", &[("size", &mb(drv.download, drv.disk))])
        };
        let u = ui.clone();
        let card = choice_with(&badge("NVIDIA", "green"), tr(&drv.name), &note, nvidia, None, move |on| {
            u.cfg.borrow_mut().nvidia = on;
            refresh_size(&u);
            if on {
                say(&u, Mood::Strong, tr("Pełna moc dla Twojej karty!"));
            }
        });
        card.set_vexpand(false);
        body.append(&card);
    }
    body.append(&label(tr("Programy z innych systemów (otworzysz je w Amethyst)"), "c-section"));
    let mut tiles = Vec::new();
    for c in &ui.catalog.compat {
        // Krótko, żeby wszystko mieściło się bez przewijania; pełne ostrzeżenie w dymku.
        let warn = if c.warning.is_some() { "  ⚠" } else { "" };
        let size = if c.download == 0 { "0 MB".to_string() } else { size(c.download) };
        let (name, short) = match c.id.as_str() {
            "deb" => (tr("Pliki .deb"), tr("Z Debiana")),
            "rpm" => (tr("Pliki .rpm"), tr("Z Fedory")),
            "aur" => ("AUR", tr("Z Arch Linux")),
            "appimage" => ("AppImage", tr("Jeden plik")),
            _ => (tr("Pliki .exe"), tr("Z Windowsa")),
        };
        let note = format!("{short}\n{size}{warn}");
        let (u, id) = (ui.clone(), c.id.clone());
        let on = ui.cfg.borrow().compat.contains(&c.id);
        let (text, colour) = format_of(&c.id);
        let mark = badge(text, colour);
        if c.id == "appimage" {
            mark.add_css_class("small");
        }
        let tile = choice_with(&mark, name, &note, on, None, move |on| {
            toggle(&mut u.cfg.borrow_mut().compat, &id, on);
            refresh_size(&u);
        });
        let tip = [Some(c.summary.as_str()), c.warning.as_deref()].into_iter().flatten().map(tr).collect::<Vec<_>>().join("\n");
        tile.set_tooltip_text(Some(&tip));
        tiles.push(tile.upcast());
    }
    body.append(&grid(3, tiles));
    body
}
