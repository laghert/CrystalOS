//! Motywy: każdy ma własne tło i układ wokół tych samych ekranów, Aksela i przycisków.

use crate::ui::{Ui, nav};
use crate::widgets::{column, label, row};
use crate::zywy::Style;
use adw::prelude::*;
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
    for w in [ui.title.upcast_ref::<gtk::Widget>(), ui.subtitle.upcast_ref(), ui.bubble.upcast_ref(), ui.zywy.upcast_ref(), ui.stack.upcast_ref(), ui.hint_box.upcast_ref(), ui.error.upcast_ref(), ui.themes.upcast_ref(), ui.back.upcast_ref(), ui.size.upcast_ref(), ui.next.upcast_ref(), ui.eta.upcast_ref(), ui.side_step.upcast_ref(), ui.side_bar.upcast_ref()] {
        free(w);
    }
    for w in ui.steps.iter().chain(&ui.dots) {
        free(w);
    }
    ui.phases.borrow_mut().clear();
    ui.frame.replace(None);
    ui.bubble.set_justify(gtk::Justification::Center);
    ui.bubble.set_max_width_chars(28);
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
    // Oryginał z 1998 nie miał dużych obrazków; pozostałe motywy je mają.
    ui.disk_art.set_visible(theme != Theme::Win9x);
    ui.disk_art.queue_draw();
    crate::ui::mark_phases(ui);
    crate::ui::relabel(ui);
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

/// Sam znak CrystalOS w zadanym rozmiarze.
fn mark(size: i32) -> gtk::Image {
    let texture = gdk::Texture::from_bytes(&glib::Bytes::from_static(include_bytes!("../assets/znak.png"))).expect("wbudowany PNG");
    let image = gtk::Image::from_paintable(Some(&texture));
    image.set_pixel_size(size);
    image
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
    main.append(&ui.hint_box);
    ui.error.set_margin_start(22);
    ui.error.set_margin_end(22);
    main.append(&ui.error);
    main
}

/// Wspólny szkielet: etapy u góry po lewej, pod nimi Aksel z dymkiem.
fn rail(ui: &Ui, width: i32) -> gtk::Box {
    let side = column(0);
    side.add_css_class("c-side");
    side.set_size_request(width, -1);
    side.append(&steps(ui));
    let spacer = column(0);
    spacer.set_vexpand(true);
    side.append(&spacer);
    ui.bubble.set_halign(gtk::Align::Center);
    ui.bubble.set_margin_top(0);
    side.append(&ui.bubble);
    side.append(&ui.zywy);
    side
}

/// Nagłówek strony i jej treść z przyciskami.
fn content(ui: &Ui) -> gtk::Box {
    let head = column(3);
    head.add_css_class("c-headline");
    head.append(&ui.title);
    head.append(&ui.subtitle);
    let content = column(0);
    content.set_hexpand(true);
    content.append(&head);
    content.append(&page_area(ui));
    content.append(&nav(ui));
    content
}

/// Ciemne szkło na rozmytej tapecie, jak w Ustawieniach CrystalDE.
fn crystal(ui: &Ui) -> (gtk::Widget, gtk::Box) {
    ui.zywy.set_look(Style::Smooth, 220, 196, None);
    let background = gtk::Picture::new();
    background.add_css_class("c-wallpaper");
    background.set_paintable(wallpaper().as_ref());
    background.set_content_fit(gtk::ContentFit::Cover);
    background.set_can_shrink(true);

    let side = rail(ui, 250);
    let brand = row(8);
    brand.append(&logo());
    if let Some(d) = dry(ui) {
        brand.append(&d);
    }
    side.append(&brand);
    let body = row(0);
    body.set_vexpand(true);
    body.append(&side);
    body.append(&content(ui));

    let window = column(0);
    window.add_css_class("c-window");
    window.set_overflow(gtk::Overflow::Hidden);
    window.set_size_request(1168, 726);
    window.set_halign(gtk::Align::Center);
    window.set_valign(gtk::Align::Center);
    window.set_vexpand(true);
    window.append(&gtk::Label::builder().label("Instalator CrystalOS").css_classes(["c-titlebar"]).build());
    window.append(&body);
    let shell = column(0);
    shell.append(&window);
    (background.upcast(), shell)
}

/// Akwarium Aksela: ten sam układ, woda w tle i klockowe kształty.
fn aqua(ui: &Ui) -> (gtk::Widget, gtk::Box) {
    ui.zywy.set_look(Style::Smooth, 250, 240, Some("Nunito"));
    let side = rail(ui, 280);
    let brand = row(8);
    brand.add_css_class("c-badge");
    brand.set_halign(gtk::Align::Start);
    brand.append(&logo());
    brand.set_margin_bottom(12);
    side.prepend(&brand);
    if let Some(d) = dry(ui) {
        side.append(&d);
    }
    let main = content(ui);
    main.add_css_class("c-desk");
    let shell = row(0);
    shell.append(&side);
    shell.append(&main);
    (crate::scena::Scena::new().upcast(), shell)
}

/// Lista etapów jak w dawnych instalatorach: kilka faz zamiast dziewięciu ekranów.
/// Każda faza to (napis, ikona, od, do) w skali „numer strony + postęp instalacji”.
fn phases(ui: &Ui, list: &[(&str, &str, f64, f64)]) -> gtk::Box {
    let column_of = column(10);
    for &(text, icon, from, to) in list {
        let line = row(10);
        line.add_css_class("c-phase");
        let mark = column(0);
        mark.add_css_class("c-bullet");
        mark.set_valign(gtk::Align::Start);
        mark.append(&gtk::Image::from_icon_name(icon));
        line.append(&mark);
        let words = label(text, "c-phase-name");
        words.set_max_width_chars(16);
        line.append(&words);
        column_of.append(&line);
        ui.phases.borrow_mut().push((line, from, to));
    }
    column_of
}

/// Mała ikona z zestawu Chicago95.
fn icon98(bytes: &'static [u8], size: i32) -> gtk::Image {
    let texture = gdk::Texture::from_bytes(&glib::Bytes::from_static(bytes)).expect("wbudowany PNG");
    let image = gtk::Image::from_paintable(Some(&texture));
    image.set_pixel_size(size);
    image.set_valign(gtk::Align::Start);
    image
}

/// Jasna, wypukła podkładka pod ikoną: na czarnym pasku ciemne ikony ginęły.
fn plate(icon: &gtk::Image) -> gtk::Box {
    let b = row(0);
    b.add_css_class("c-plate");
    b.set_valign(gtk::Align::Start);
    b.set_halign(gtk::Align::Start);
    b.append(icon);
    b
}

macro_rules! win98 {
    ($name:literal) => {
        include_bytes!(concat!("../assets/win98/", $name, ".png")).as_slice()
    };
}

/// Układ z roku 1998: czarny pasek etapów, niebieski deseń i małe szare okno pośrodku.
fn win9x(ui: &Ui) -> (gtk::Widget, gtk::Box) {
    ui.zywy.set_look(Style::Pixel, 130, 122, Some("CrystalPixel"));
    let header = row(10);
    header.add_css_class("c-header");
    let brand = row(10);
    brand.set_halign(gtk::Align::Center);
    brand.set_hexpand(true);
    brand.append(&mark(30));
    brand.append(&gtk::Label::builder().label("Instalator CrystalOS 98").css_classes(["c-banner"]).build());
    header.append(&brand);

    let side = column(12);
    side.add_css_class("c-side");
    side.set_size_request(220, -1);
    let list = column(12);
    for (text, bytes, from, to) in [
        ("Przygotowanie instalatora", win98!("edit-paste"), 0.0, 2.0),
        ("Zbieranie informacji o komputerze", win98!("computer"), 2.0, 8.0),
        ("Kopiowanie plików CrystalOS", win98!("edit-copy"), 8.0, 8.5),
        ("Konfigurowanie sprzętu i ustawień", win98!("preferences-system"), 8.5, 9.0),
        ("Ponowne uruchomienie komputera", win98!("system-reboot"), 9.0, 10.0),
    ] {
        let line = row(10);
        line.add_css_class("c-phase");
        line.append(&plate(&icon98(bytes, 32)));
        let words = label(text, "c-phase-name");
        words.set_max_width_chars(20);
        line.append(&words);
        list.append(&line);
        ui.phases.borrow_mut().push((line, from, to));
    }
    side.append(&list);
    side.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let time = row(10);
    time.append(&plate(&icon98(win98!("clock"), 32)));
    let texts = column(2);
    let estimate = label("Szacowany czas do końca:", "c-phase-name");
    estimate.set_max_width_chars(16);
    texts.append(&estimate);
    texts.append(&ui.eta);
    time.append(&texts);
    side.append(&time);
    side.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    ui.bubble.set_halign(gtk::Align::Start);
    ui.bubble.set_margin_top(0);
    ui.bubble.set_justify(gtk::Justification::Left);
    ui.bubble.set_max_width_chars(20);
    side.append(&ui.bubble);
    side.append(&ui.zywy);
    let spacer = column(0);
    spacer.set_vexpand(true);
    side.append(&spacer);
    // Plik ma 460 px szerokości i bez ograniczenia rozpycha cały pasek.
    let logo = png(include_bytes!("../assets/ll-wide.png"), 180, 30, "Laghert Labs");
    side.append(&adw::Clamp::builder().maximum_size(180).child(&logo).build());

    let dialog = column(0);
    dialog.add_css_class("c-window");
    dialog.set_size_request(840, 600);
    dialog.set_halign(gtk::Align::Center);
    dialog.set_valign(gtk::Align::Center);
    dialog.set_vexpand(true);
    let bar = gtk::CenterBox::new();
    bar.add_css_class("c-titlebar");
    bar.set_center_widget(Some(&gtk::Label::new(Some("Instalator CrystalOS 98"))));
    dialog.append(&bar);
    let inside = row(0);
    inside.set_vexpand(true);
    let art = column(0);
    art.add_css_class("c-art");
    art.append(&icon98(win98!("computer"), 64));
    inside.append(&art);
    let content = column(0);
    content.set_hexpand(true);
    let head = column(2);
    head.add_css_class("c-headline");
    head.append(&ui.title);
    head.append(&ui.subtitle);
    content.append(&head);
    content.append(&page_area(ui));
    inside.append(&content);
    dialog.append(&inside);
    let buttons = row(8);
    buttons.add_css_class("c-nav");
    buttons.append(&gtk::Box::builder().hexpand(true).build());
    buttons.append(&ui.back);
    buttons.append(&ui.next);
    dialog.append(&buttons);

    let desk = column(0);
    desk.add_css_class("c-desk");
    desk.set_hexpand(true);
    desk.append(&dialog);
    let under = row(12);
    under.append(&ui.themes);
    under.append(&gtk::Box::builder().hexpand(true).build());
    if let Some(d) = dry(ui) {
        under.append(&d);
    }
    under.append(&ui.size);
    desk.append(&under);
    let middle = row(0);
    middle.set_vexpand(true);
    middle.append(&side);
    middle.append(&desk);
    let shell = column(0);
    shell.append(&header);
    shell.append(&middle);
    (flat("c-wallpaper"), shell)
}

/// Układ z roku 2001: granatowe pasy, lista faz z kulkami, czas i zielony pasek po lewej.
/// W czasie instalacji po prawej zostaje sam biały tekst, tak jak w pierwowzorze.
fn xp(ui: &Ui) -> (gtk::Widget, gtk::Box) {
    ui.zywy.set_look(Style::Solid, 190, 172, Some("Open Sans"));
    let top = row(10);
    top.add_css_class("c-header");
    top.append(&mark(36));
    top.append(&gtk::Label::builder().label("CrystalOS").css_classes(["c-banner"]).build());
    let era = gtk::Label::builder().label("xp").css_classes(["c-banner-era"]).build();
    era.set_valign(gtk::Align::Start);
    top.append(&era);
    let spacer = row(0);
    spacer.set_hexpand(true);
    top.append(&spacer);
    if let Some(d) = dry(ui) {
        top.append(&d);
    }

    let side = column(12);
    side.add_css_class("c-side");
    side.set_size_request(270, -1);
    side.append(&phases(ui, &[
        ("Zbieranie informacji", "object-select-symbolic", 0.0, 3.0),
        ("Wybór pulpitu i sterowników", "object-select-symbolic", 3.0, 5.0),
        ("Przygotowanie instalacji", "object-select-symbolic", 5.0, 8.0),
        ("Instalowanie CrystalOS", "object-select-symbolic", 8.0, 9.0),
        ("Kończenie instalacji", "object-select-symbolic", 9.0, 10.0),
    ]));
    let time = column(0);
    time.add_css_class("c-time");
    time.append(&label("Instalacja potrwa jeszcze:", "c-phase-name"));
    ui.eta.set_margin_start(20);
    time.append(&ui.eta);
    side.append(&time);
    let meter = column(3);
    meter.append(&ui.side_step);
    meter.append(&ui.side_bar);
    side.append(&meter);
    let spacer = column(0);
    spacer.set_vexpand(true);
    side.append(&spacer);
    ui.bubble.set_halign(gtk::Align::Center);
    ui.bubble.set_margin_top(0);
    side.append(&ui.bubble);
    side.append(&ui.zywy);

    let dialog = column(0);
    dialog.add_css_class("c-window");
    dialog.set_vexpand(true);
    dialog.set_overflow(gtk::Overflow::Hidden);
    let titlebar = row(0);
    titlebar.add_css_class("c-titlebar");
    let name = label("Instalator CrystalOS", "c-bar-name");
    name.set_hexpand(true);
    titlebar.append(&name);
    titlebar.append(&gtk::Label::builder().label("×").css_classes(["c-close"]).build());
    dialog.append(&titlebar);
    let head = row(10);
    head.add_css_class("c-headline");
    let words = column(2);
    words.set_hexpand(true);
    words.append(&ui.title);
    words.append(&ui.subtitle);
    head.append(&words);
    head.append(&mark(40));
    dialog.append(&head);
    dialog.append(&page_area(ui));
    let buttons = row(10);
    buttons.add_css_class("c-nav");
    buttons.append(&gtk::Box::builder().hexpand(true).build());
    buttons.append(&ui.back);
    buttons.append(&ui.next);
    dialog.append(&buttons);
    ui.frame.replace(Some((dialog.clone(), titlebar.upcast())));

    let desk = column(0);
    desk.add_css_class("c-desk");
    desk.set_hexpand(true);
    desk.append(&dialog);
    let middle = row(0);
    middle.set_vexpand(true);
    middle.append(&side);
    middle.append(&desk);
    let footer = row(12);
    footer.add_css_class("c-footer");
    footer.append(&ui.themes);
    let spacer = row(0);
    spacer.set_hexpand(true);
    footer.append(&spacer);
    footer.append(&ui.size);
    let dots = row(8);
    dots.set_valign(gtk::Align::Center);
    for d in &ui.dots {
        dots.append(d);
    }
    footer.append(&dots);
    let shell = column(0);
    shell.append(&top);
    shell.append(&middle);
    shell.append(&footer);
    (flat("c-wallpaper"), shell)
}

/// Tapeta CrystalDE, rozmyta jak na ekranie blokady. Bez niej zostaje ciemne tło.
fn wallpaper() -> Option<gdk::Texture> {
    thread_local!(static CACHE: std::cell::OnceCell<Option<gdk::Texture>> = const { std::cell::OnceCell::new() });
    CACHE.with(|c| c.get_or_init(load_wallpaper).clone())
}

fn load_wallpaper() -> Option<gdk::Texture> {
    let name = "wallpaper-crystal-onyx.jpg";
    let paths = [format!("/usr/share/crystalde/{name}"), format!("{}/../../../CrystalDE/assets/{name}", env!("CARGO_MANIFEST_DIR"))];
    let path = paths.iter().find(|p| std::path::Path::new(p).exists())?;
    // Czytnik JPEG wbudowany w GTK: gdk-pixbuf idzie przez osobny program, który w instalatorze zawodził.
    let full = gdk::Texture::from_filename(path).inspect_err(|e| eprintln!("tapeta {path}: {e}")).ok()?;
    let (fw, fh) = (full.width() as usize, full.height() as usize);
    let mut pixels = vec![0u8; fw * fh * 4];
    full.download(&mut pixels, fw * 4);
    let (data, w, h) = shrink(&pixels, fw, fh, 480);
    let mut data = data;
    let stride = w * 4;
    for _ in 0..3 {
        blur(&mut data, w, h, 4, stride, 4, 3);
        blur(&mut data, h, w, stride, 4, 4, 3);
    }
    Some(gdk::MemoryTexture::new(w as i32, h as i32, gdk::MemoryFormat::B8g8r8a8Premultiplied, &glib::Bytes::from_owned(data), stride).upcast())
}

/// Zmniejsza obraz czterobajtowych pikseli do szerokości około `width`, uśredniając kwadraty.
fn shrink(pixels: &[u8], w: usize, h: usize, width: usize) -> (Vec<u8>, usize, usize) {
    let step = (w / width).max(1);
    let (nw, nh) = (w / step, h / step);
    let mut out = vec![0u8; nw * nh * 4];
    for y in 0..nh {
        for x in 0..nw {
            for c in 0..4 {
                let sum: u32 = (0..step).flat_map(|dy| (0..step).map(move |dx| (dy, dx))).map(|(dy, dx)| u32::from(pixels[((y * step + dy) * w + x * step + dx) * 4 + c])).sum();
                out[(y * nw + x) * 4 + c] = (sum / (step * step) as u32) as u8;
            }
        }
    }
    (out, nw, nh)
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

#[cfg(test)]
mod tests {
    #[test]
    fn shrinking_averages_the_pixels() {
        let pixels = [[0u8; 4], [100; 4], [200; 4], [100; 4]].concat();
        let (out, w, h) = super::shrink(&pixels, 2, 2, 1);
        assert_eq!((out, w, h), (vec![100; 4], 1, 1));
    }
}
