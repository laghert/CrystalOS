//! Motywy: każdy ma własne tło i układ wokół tych samych ekranów, Aksela i przycisków.

use crate::ui::{Ui, nav};
use crate::widgets::{column, label, row};
use crate::zywy::Style;
use adw::prelude::*;
use gtk::gdk_pixbuf::Pixbuf;
use gtk::{gdk, glib};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Theme {
    #[default]
    Crystal,
    Aqua,
    Win9x,
    Xp,
}

impl Theme {
    const ALL: [(Theme, &str, &str); 4] = [(Theme::Crystal, "crystal", "Crystal"), (Theme::Aqua, "akwarium", "Akwarium"), (Theme::Win9x, "win9x", "Retro 98"), (Theme::Xp, "xp", "Retro XP")];

    pub fn parse(name: &str) -> Option<Theme> {
        Self::ALL.iter().find(|t| t.1 == name).map(|t| t.0)
    }

    pub fn next(self) -> Theme {
        let at = Self::ALL.iter().position(|t| t.0 == self).unwrap_or(0);
        Self::ALL[(at + 1) % Self::ALL.len()].0
    }

    fn name(self) -> &'static str {
        Self::ALL.iter().find(|t| t.0 == self).map_or("", |t| t.2)
    }

    fn class(self) -> &'static str {
        match self {
            Theme::Crystal => "t-crystal",
            Theme::Aqua => "t-aqua",
            Theme::Win9x => "t-win9x",
            Theme::Xp => "t-xp",
        }
    }
}

/// Wyjmuje wspólny element z poprzedniego układu.
fn free(widget: &impl IsA<gtk::Widget>) {
    if let Some(parent) = widget.parent().and_downcast::<gtk::Box>() {
        parent.remove(widget);
    }
}

pub fn apply(ui: &Rc<Ui>, theme: Theme) {
    ui.theme.set(theme);
    ui.themes.set_label(&format!("Motyw: {}", theme.name()));
    for w in [ui.title.upcast_ref::<gtk::Widget>(), ui.subtitle.upcast_ref(), ui.bubble.upcast_ref(), ui.zywy.upcast_ref(), ui.stack.upcast_ref(), ui.error.upcast_ref(), ui.themes.upcast_ref(), ui.back.upcast_ref(), ui.size.upcast_ref(), ui.next.upcast_ref()] {
        free(w);
    }
    for w in ui.steps.iter().chain(&ui.dots) {
        free(w);
    }
    while let Some(child) = ui.shell.first_child() {
        ui.shell.remove(&child);
    }
    ui.win.set_css_classes(&["crystal-installer", theme.class()]);
    let (background, shell) = match theme {
        Theme::Crystal => crystal(ui),
        Theme::Aqua => aqua(ui),
        Theme::Win9x => win9x(ui),
        Theme::Xp => xp(ui),
    };
    ui.stage.set_child(Some(&background));
    shell.set_hexpand(true);
    shell.set_vexpand(true);
    ui.shell.append(&shell);
    // Po przełożeniu przycisku Enter nadal ma znaczyć „Dalej”.
    ui.win.set_default_widget(Some(&ui.next));
}

fn flat(class: &str) -> gtk::Widget {
    gtk::Box::builder().css_classes([class]).build().upcast()
}

fn steps(ui: &Ui) -> gtk::Box {
    let list = column(3);
    for s in &ui.steps {
        list.append(s);
    }
    list
}

fn png(bytes: &'static [u8], width: i32, height: i32, name: &str) -> gtk::Picture {
    let picture = gtk::Picture::for_paintable(&gdk::Texture::from_bytes(&glib::Bytes::from_static(bytes)).expect("wbudowany PNG"));
    picture.set_can_shrink(true);
    picture.set_size_request(width, height);
    picture.set_halign(gtk::Align::Start);
    picture.set_hexpand(false);
    picture.set_content_fit(gtk::ContentFit::ScaleDown);
    picture.set_alternative_text(Some(name));
    picture
}

fn logo() -> gtk::Picture {
    png(include_bytes!("../assets/logo.png"), 153, 36, "CrystalOS")
}

fn dry(ui: &Ui) -> Option<gtk::Label> {
    (!ui.live).then(|| gtk::Label::builder().label("Tryb na sucho").css_classes(["c-dry"]).halign(gtk::Align::Start).valign(gtk::Align::Center).build())
}

fn page_area(ui: &Ui) -> gtk::Box {
    let main = column(0);
    main.set_hexpand(true);
    main.set_vexpand(true);
    main.append(&ui.stack);
    ui.error.set_margin_start(22);
    ui.error.set_margin_end(22);
    main.append(&ui.error);
    main
}

/// Ciemne szkło na rozmytej tapecie, jak w Ustawieniach CrystalDE.
fn crystal(ui: &Ui) -> (gtk::Widget, gtk::Box) {
    ui.zywy.set_look(Style::Smooth, 220, 184, None);
    let background = gtk::Picture::new();
    background.add_css_class("c-wallpaper");
    background.set_paintable(wallpaper().as_ref());
    background.set_content_fit(gtk::ContentFit::Cover);
    background.set_can_shrink(true);

    let side = column(0);
    side.add_css_class("c-side");
    side.set_size_request(232, -1);
    side.append(&steps(ui));
    let spacer = column(0);
    spacer.set_vexpand(true);
    side.append(&spacer);
    side.append(&logo());
    if let Some(d) = dry(ui) {
        side.append(&d);
    }

    let hero = row(10);
    hero.add_css_class("c-hero");
    hero.set_overflow(gtk::Overflow::Hidden);
    let words = column(5);
    words.set_hexpand(true);
    words.set_valign(gtk::Align::Center);
    words.append(&ui.title);
    words.append(&ui.subtitle);
    ui.bubble.set_halign(gtk::Align::Start);
    ui.bubble.set_margin_top(10);
    words.append(&ui.bubble);
    hero.append(&words);
    hero.append(&ui.zywy);

    let content = column(0);
    content.set_hexpand(true);
    content.append(&hero);
    content.append(&page_area(ui));
    content.append(&nav(ui));
    let body = row(0);
    body.set_vexpand(true);
    body.append(&side);
    body.append(&content);

    let window = column(0);
    window.add_css_class("c-window");
    window.set_overflow(gtk::Overflow::Hidden);
    window.set_size_request(1120, 752);
    window.set_halign(gtk::Align::Center);
    window.set_valign(gtk::Align::Center);
    window.append(&gtk::Label::builder().label("Instalator CrystalOS").css_classes(["c-titlebar"]).build());
    window.append(&body);
    let shell = column(0);
    window.set_vexpand(true);
    shell.append(&window);
    (background.upcast(), shell)
}

/// Akwarium Aksela: duża maskotka i klockowe przyciski.
fn aqua(ui: &Ui) -> (gtk::Widget, gtk::Box) {
    ui.zywy.set_look(Style::Smooth, 370, 400, Some("Nunito"));
    let header = row(14);
    header.add_css_class("c-header");
    let badge = row(0);
    badge.add_css_class("c-badge");
    badge.set_valign(gtk::Align::Center);
    badge.append(&logo());
    header.append(&badge);
    let dots = row(7);
    dots.set_hexpand(true);
    dots.set_halign(gtk::Align::Center);
    for d in &ui.dots {
        dots.append(d);
    }
    header.append(&dots);
    if let Some(d) = dry(ui) {
        header.append(&d);
    }

    let side = column(6);
    side.set_valign(gtk::Align::End);
    side.set_margin_start(16);
    side.set_margin_bottom(14);
    ui.bubble.set_halign(gtk::Align::Center);
    ui.bubble.set_margin_top(0);
    side.append(&ui.bubble);
    side.append(&ui.zywy);

    let main = column(2);
    main.set_hexpand(true);
    let head = column(2);
    head.add_css_class("c-headline");
    head.append(&ui.title);
    head.append(&ui.subtitle);
    main.append(&head);
    main.append(&page_area(ui));
    main.append(&nav(ui));
    let middle = row(0);
    middle.set_vexpand(true);
    middle.append(&side);
    middle.append(&main);
    let shell = column(0);
    shell.append(&header);
    shell.append(&middle);
    (crate::scena::Scena::new().upcast(), shell)
}

/// Instalator z lat 90.: etapy po lewej, Aksel tam, gdzie bywał szacowany czas.
fn win9x(ui: &Ui) -> (gtk::Widget, gtk::Box) {
    ui.zywy.set_look(Style::Pixel, 230, 214, Some("CrystalPixel"));
    let side = column(8);
    side.add_css_class("c-side");
    side.set_size_request(270, -1);
    side.append(&png(include_bytes!("../assets/ll-wide.png"), 230, 58, "Laghert Labs"));
    side.append(&steps(ui));
    let spacer = column(0);
    spacer.set_vexpand(true);
    side.append(&spacer);
    ui.bubble.set_halign(gtk::Align::Fill);
    ui.bubble.set_margin_top(0);
    side.append(&ui.bubble);
    side.append(&ui.zywy);

    let dialog = column(0);
    dialog.add_css_class("c-window");
    dialog.set_vexpand(true);
    dialog.set_hexpand(true);
    let bar = row(0);
    bar.add_css_class("c-titlebar");
    let name = label("Instalator CrystalOS", "c-bar-name");
    name.set_hexpand(true);
    bar.append(&name);
    bar.append(&gtk::Label::builder().label("×").css_classes(["c-close"]).build());
    dialog.append(&bar);
    let head = column(2);
    head.add_css_class("c-headline");
    head.append(&ui.title);
    head.append(&ui.subtitle);
    dialog.append(&head);
    dialog.append(&page_area(ui));
    dialog.append(&nav(ui));

    let right = column(10);
    right.add_css_class("c-desk");
    right.set_hexpand(true);
    let banner = row(10);
    let big = label("Instalator CrystalOS", "c-banner");
    big.set_hexpand(true);
    banner.append(&big);
    if let Some(d) = dry(ui) {
        banner.append(&d);
    }
    right.append(&banner);
    right.append(&dialog);
    let shell = row(0);
    shell.append(&side);
    shell.append(&right);
    (flat("c-wallpaper"), shell)
}

/// Instalator z początku wieku: granatowe pasy i lista etapów na niebieskim.
fn xp(ui: &Ui) -> (gtk::Widget, gtk::Box) {
    ui.zywy.set_look(Style::Solid, 270, 250, Some("Open Sans"));
    let top = row(12);
    top.add_css_class("c-header");
    top.append(&logo());
    let spacer = row(0);
    spacer.set_hexpand(true);
    top.append(&spacer);
    if let Some(d) = dry(ui) {
        top.append(&d);
    }

    let side = column(6);
    side.add_css_class("c-side");
    side.set_size_request(300, -1);
    side.append(&steps(ui));
    let spacer = column(0);
    spacer.set_vexpand(true);
    side.append(&spacer);
    ui.bubble.set_halign(gtk::Align::Center);
    ui.bubble.set_margin_top(0);
    side.append(&ui.bubble);
    side.append(&ui.zywy);

    let main = column(0);
    main.add_css_class("c-desk");
    main.set_hexpand(true);
    let head = column(2);
    head.add_css_class("c-headline");
    head.append(&ui.title);
    head.append(&ui.subtitle);
    main.append(&head);
    main.append(&page_area(ui));
    let middle = row(0);
    middle.set_vexpand(true);
    middle.append(&side);
    middle.append(&main);
    let shell = column(0);
    shell.append(&top);
    shell.append(&middle);
    let bottom = nav(ui);
    bottom.add_css_class("c-footer");
    shell.append(&bottom);
    (flat("c-wallpaper"), shell)
}

/// Tapeta CrystalDE, rozmyta jak na ekranie blokady. Bez niej zostaje ciemne tło.
fn wallpaper() -> Option<gdk::Texture> {
    thread_local!(static CACHE: std::cell::OnceCell<Option<gdk::Texture>> = const { std::cell::OnceCell::new() });
    CACHE.with(|c| c.get_or_init(load_wallpaper).clone())
}

fn load_wallpaper() -> Option<gdk::Texture> {
    let name = "wallpaper-crystal-onyx.jpg";
    let pix = [
        format!("/usr/share/crystalde/{name}"),
        format!("{}/../../../CrystalDE/assets/{name}", env!("CARGO_MANIFEST_DIR")),
    ]
    .iter()
    .find_map(|p| Pixbuf::from_file_at_scale(p, 480, 270, false).ok())?;
    let (w, h, stride, n) = (pix.width() as usize, pix.height() as usize, pix.rowstride() as usize, pix.n_channels() as usize);
    let mut data = pix.read_pixel_bytes().to_vec();
    for _ in 0..3 {
        blur(&mut data, w, h, n, stride, n, 3);
        blur(&mut data, h, w, stride, n, n, 3);
    }
    let format = if n == 4 { gdk::MemoryFormat::R8g8b8a8 } else { gdk::MemoryFormat::R8g8b8 };
    Some(gdk::MemoryTexture::new(w as i32, h as i32, format, &glib::Bytes::from_owned(data), stride).upcast())
}

/// Rozmycie pudełkowe wzdłuż jednej osi: `step` to odstęp między pikselami linii, `line` między liniami.
fn blur(data: &mut [u8], len: usize, lines: usize, step: usize, line: usize, channels: usize, radius: usize) {
    let mut copy = vec![0u8; len];
    for l in 0..lines {
        for c in 0..channels {
            let at = |i: usize| l * line + i * step + c;
            for (i, v) in copy.iter_mut().enumerate() {
                *v = data[at(i)];
            }
            for i in 0..len {
                let slice = &copy[i.saturating_sub(radius)..(i + radius + 1).min(len)];
                data[at(i)] = (slice.iter().map(|&v| u32::from(v)).sum::<u32>() / slice.len() as u32) as u8;
            }
        }
    }
}
