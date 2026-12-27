//! Klocki, z których są zbudowane ekrany. Wygląd nadają im arkusze motywów (klasy `c-*`).

use crate::i18n::tr;
use gtk::prelude::*;

pub fn label(text: &str, class: &str) -> gtk::Label {
    gtk::Label::builder().label(text).xalign(0.0).wrap(true).css_classes([class]).build()
}

pub fn column(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}

pub fn row(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, spacing)
}

/// Kolorowy kafelek z ikoną.
pub fn tile(icon: &str, colour: &str) -> gtk::Box {
    let b = gtk::Box::builder().css_classes(["c-tile", colour]).valign(gtk::Align::Center).halign(gtk::Align::Center).build();
    let image = gtk::Image::from_icon_name(icon);
    image.set_hexpand(true);
    b.append(&image);
    // Ikona ma wypełniać kafelek, ale sam kafelek nie może rozpychać wiersza.
    b.set_hexpand(false);
    b
}

/// Karta z nagłówkiem zrośniętym z zawartością.
pub fn card(title: &str, icon: &str, colour: &str) -> (gtk::Box, gtk::Box) {
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["c-card"]).overflow(gtk::Overflow::Hidden).hexpand(true).build();
    let head = gtk::Box::builder().spacing(9).css_classes(["c-head"]).build();
    head.append(&tile(icon, colour));
    head.append(&label(title, "c-head-name"));
    card.append(&head);
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["c-body"]).build();
    card.append(&body);
    (card, body)
}

/// Pole formularza: karta, której zawartością jest jedna kontrolka.
pub fn field(title: &str, icon: &str, colour: &str, control: &impl IsA<gtk::Widget>) -> gtk::Box {
    let (card, body) = card(title, icon, colour);
    card.add_css_class("c-field");
    control.as_ref().update_property(&[gtk::accessible::Property::Label(title)]);
    body.append(control);
    card
}

pub fn entry(text: &str, placeholder: &str) -> gtk::Entry {
    gtk::Entry::builder().text(text).placeholder_text(placeholder).hexpand(true).activates_default(true).css_classes(["c-entry"]).build()
}

/// Pole hasła z okiem do pokazywania; `seen` dostaje nowy stan.
pub fn secret(placeholder: &str, seen: impl Fn(bool) + 'static) -> gtk::Entry {
    let e = entry("", placeholder);
    e.set_visibility(false);
    e.set_input_purpose(gtk::InputPurpose::Password);
    e.set_secondary_icon_name(Some("view-reveal-symbolic"));
    e.set_icon_tooltip_text(gtk::EntryIconPosition::Secondary, Some(tr("Pokaż albo ukryj hasło")));
    e.connect_icon_release(move |e, _| {
        let show = !gtk::prelude::EntryExt::is_visible(e);
        gtk::prelude::EntryExt::set_visibility(e, show);
        e.set_secondary_icon_name(Some(if show { "view-conceal-symbolic" } else { "view-reveal-symbolic" }));
        seen(show);
    });
    e
}

/// Duży kafel do wyboru. Przy `group` działa jak przycisk radiowy.
pub fn choice(icon: &str, colour: &str, title: &str, note: &str, on: bool, group: Option<&gtk::ToggleButton>, set: impl Fn(bool) + 'static) -> gtk::ToggleButton {
    choice_with(&tile(icon, colour), title, note, on, group, set)
}

/// Kafel z dowolnym obrazkiem z przodu (ikona aplikacji, znaczek formatu).
pub fn choice_with(prefix: &impl IsA<gtk::Widget>, title: &str, note: &str, on: bool, group: Option<&gtk::ToggleButton>, set: impl Fn(bool) + 'static) -> gtk::ToggleButton {
    // Bez odstępu w wierszu: ukryty kwadracik nie może go zajmować.
    let inner = row(0);
    // Kwadracik po lewej pokazują motywy retro, ptaszek po prawej pozostałe.
    let check = gtk::Image::from_icon_name("object-select-symbolic");
    check.add_css_class("c-box");
    check.set_valign(gtk::Align::Center);
    inner.append(&check);
    inner.append(prefix);
    let texts = column(1);
    texts.set_hexpand(true);
    texts.set_margin_start(12);
    texts.set_margin_end(12);
    texts.set_valign(gtk::Align::Center);
    texts.append(&label(title, "c-title"));
    if !note.is_empty() {
        texts.append(&label(note, "c-note"));
    }
    inner.append(&texts);
    let mark = gtk::Image::from_icon_name("object-select-symbolic");
    mark.add_css_class("c-mark");
    mark.set_valign(gtk::Align::Center);
    inner.append(&mark);
    let button = gtk::ToggleButton::builder().child(&inner).active(on).hexpand(true).vexpand(true).css_classes(["c-choice"]).build();
    button.set_group(group);
    button.update_property(&[gtk::accessible::Property::Label(title)]);
    button.connect_toggled(move |b| set(b.is_active()));
    button
}

/// Mały znaczek z tekstem, np. „.deb” albo „Polecane”.
pub fn badge(text: &str, colour: &str) -> gtk::Label {
    gtk::Label::builder().label(text).css_classes(["c-format", colour]).valign(gtk::Align::Center).halign(gtk::Align::Center).build()
}

/// Siatka o równych kolumnach.
pub fn grid(columns: usize, children: impl IntoIterator<Item = gtk::Widget>) -> gtk::Grid {
    let grid = gtk::Grid::builder().row_spacing(12).column_spacing(12).column_homogeneous(true).build();
    for (i, child) in children.into_iter().enumerate() {
        // Kafle rosną razem z miejscem, ale nie w nieskończoność.
        if child.has_css_class("c-choice") {
            child.set_size_request(-1, 68);
        }
        grid.attach(&child, (i % columns) as i32, (i / columns) as i32, 1, 1);
    }
    grid
}

pub fn dropdown(items: &[&str], selected: u32, set: impl Fn(usize) + 'static) -> gtk::DropDown {
    let drop = gtk::DropDown::from_strings(items);
    drop.set_selected(selected);
    drop.add_css_class("c-drop");
    drop.set_hexpand(true);
    drop.connect_selected_notify(move |d| set(d.selected() as usize));
    drop
}

/// Kręcące się kółko w miejscu listy, która dopiero się wczytuje.
pub fn spinner() -> gtk::Spinner {
    gtk::Spinner::builder().spinning(true).halign(gtk::Align::Center).valign(gtk::Align::Center).vexpand(true).css_classes(["c-spinner"]).build()
}
