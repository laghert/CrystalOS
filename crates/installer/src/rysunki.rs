//! Rysunki na ekranie dysku: nośniki i wykres podziału. Jedna kompozycja, skóra zależna od motywu.

use crate::theme::Theme;
use gtk::cairo::{Context, LinearGradient, RadialGradient};
use std::f64::consts::{PI, TAU};

pub type Rgb = (f64, f64, f64);

const INK: Rgb = (0.16, 0.06, 0.36);

/// Kolory części dysku: rozruch, system, wymiana, wolne.
pub fn palette(theme: Theme) -> [Rgb; 4] {
    let hex = |v: u32| (f64::from(v >> 16) / 255.0, f64::from((v >> 8) & 255) / 255.0, f64::from(v & 255) / 255.0);
    match theme {
        Theme::Crystal => [hex(0x8b93a7), hex(0x3584e4), hex(0xb267e6), hex(0x2fc58a)],
        Theme::Aqua => [hex(0xffd35c), hex(0x7fe0ff), hex(0xff8fd0), hex(0xa6f08a)],
        // Kolory z dawnych „Właściwości dysku”: granat, fiolet, czerwień i turkus.
        Theme::Win9x => [hex(0x808000), hex(0x0000ff), hex(0x800080), hex(0xff00ff)],
        Theme::Xp => [hex(0xf0a020), hex(0x2a5fd8), hex(0x9a4fd0), hex(0xd850c8)],
    }
}

fn rgb(cr: &Context, c: Rgb) {
    cr.set_source_rgb(c.0, c.1, c.2);
}

fn shade(c: Rgb, k: f64) -> Rgb {
    let f = |v: f64| if k >= 0.0 { v + (1.0 - v) * k } else { v * (1.0 + k) };
    (f(c.0), f(c.1), f(c.2))
}

fn round(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, PI * 1.5);
    cr.close_path();
}

/// Wypełnia bieżący kształt tak, jak w danym motywie wygląda „materiał”.
fn surface(cr: &Context, theme: Theme, colour: Rgb, y: f64, h: f64) {
    match theme {
        Theme::Crystal | Theme::Xp => {
            let g = LinearGradient::new(0.0, y, 0.0, y + h);
            let (top, bottom) = if theme == Theme::Xp { (0.55, -0.15) } else { (0.18, -0.22) };
            let (t, b) = (shade(colour, top), shade(colour, bottom));
            g.add_color_stop_rgb(0.0, t.0, t.1, t.2);
            g.add_color_stop_rgb(1.0, b.0, b.1, b.2);
            let _ = cr.set_source(&g);
            let _ = cr.fill_preserve();
            rgb(cr, shade(colour, -0.45));
            cr.set_line_width(1.0);
            let _ = cr.stroke();
        }
        Theme::Aqua => {
            rgb(cr, colour);
            let _ = cr.fill_preserve();
            rgb(cr, INK);
            cr.set_line_width(3.0);
            let _ = cr.stroke();
        }
        Theme::Win9x => {
            rgb(cr, colour);
            let _ = cr.fill_preserve();
            rgb(cr, (0.0, 0.0, 0.0));
            cr.set_line_width(1.0);
            let _ = cr.stroke();
        }
    }
}

/// Nośnik w polu 56×56: kostka NVMe, dysk SSD, talerzowy albo pendrive.
pub fn drive(cr: &Context, theme: Theme, medium: &str) {
    if theme == Theme::Win9x {
        cr.set_antialias(gtk::cairo::Antialias::None);
    }
    let r = |v: f64| if theme == Theme::Win9x { 0.0 } else { v };
    let metal = if theme == Theme::Win9x { (0.75, 0.75, 0.75) } else { (0.62, 0.66, 0.76) };
    match medium {
        "NVMe" => {
            round(cr, 16.0, 4.0, 24.0, 48.0, r(4.0));
            surface(cr, theme, if theme == Theme::Win9x { (0.0, 0.5, 0.0) } else { (0.16, 0.55, 0.45) }, 4.0, 48.0);
            for (y, h) in [(10.0, 13.0), (27.0, 13.0)] {
                round(cr, 21.0, y, 14.0, h, r(2.0));
                surface(cr, theme, (0.14, 0.14, 0.2), y, h);
            }
            for i in 0..4 {
                cr.rectangle(19.0 + f64::from(i) * 5.0, 45.0, 3.0, 7.0);
                rgb(cr, (0.95, 0.78, 0.25));
                let _ = cr.fill();
            }
        }
        "Dysk talerzowy" => {
            round(cr, 9.0, 4.0, 38.0, 48.0, r(5.0));
            surface(cr, theme, metal, 4.0, 48.0);
            cr.new_sub_path();
            cr.arc(28.0, 24.0, 15.0, 0.0, TAU);
            surface(cr, theme, shade(metal, 0.35), 9.0, 30.0);
            cr.new_sub_path();
            cr.arc(28.0, 24.0, 4.0, 0.0, TAU);
            surface(cr, theme, (0.3, 0.32, 0.4), 20.0, 8.0);
            cr.move_to(40.0, 45.0);
            cr.line_to(30.0, 27.0);
            rgb(cr, (0.2, 0.2, 0.26));
            cr.set_line_width(3.0);
            let _ = cr.stroke();
        }
        "USB" => {
            round(cr, 20.0, 3.0, 16.0, 14.0, r(2.0));
            surface(cr, theme, shade(metal, 0.3), 3.0, 14.0);
            for x in [23.0, 30.0] {
                cr.rectangle(x, 7.0, 3.0, 4.0);
                rgb(cr, (0.2, 0.2, 0.26));
                let _ = cr.fill();
            }
            round(cr, 16.0, 16.0, 24.0, 37.0, r(7.0));
            surface(cr, theme, (0.93, 0.45, 0.2), 16.0, 37.0);
        }
        _ => {
            round(cr, 8.0, 6.0, 40.0, 44.0, r(6.0));
            surface(cr, theme, (0.22, 0.24, 0.32), 6.0, 44.0);
            round(cr, 13.0, 12.0, 30.0, 22.0, r(3.0));
            surface(cr, theme, (0.3, 0.55, 0.9), 12.0, 22.0);
            for x in [13.0, 43.0] {
                cr.new_sub_path();
                cr.arc(x, 44.0, 2.0, 0.0, TAU);
                rgb(cr, shade(metal, 0.3));
                let _ = cr.fill();
            }
        }
    }
}

/// Udziały części w kole; małe dostają minimum, żeby było je widać.
pub fn slices(parts: &[f64; 4]) -> [f64; 4] {
    let total: f64 = parts.iter().sum::<f64>().max(0.01);
    let raw = parts.map(|p| if p <= 0.0 { 0.0 } else { (p / total).max(0.045) });
    let sum: f64 = raw.iter().sum::<f64>().max(0.01);
    raw.map(|p| p / sum)
}

/// Wykres podziału w polu `w`×`h`: w retro trójwymiarowy „tort”, w pozostałych pierścień.
/// `centre` to napis w środku pierścienia (rozmiar dysku i podpis pod nim).
pub fn chart(cr: &Context, theme: Theme, w: f64, h: f64, parts: &[f64; 4], centre: (&str, &str), font: &str) {
    let colours = palette(theme);
    let shares = slices(parts);
    let (cx, cy) = (w / 2.0, h / 2.0);
    let mut start = -PI / 2.0;
    let arcs: Vec<(f64, f64, Rgb)> = shares.iter().zip(colours).filter(|(s, _)| **s > 0.0).map(|(s, c)| {
        let a = start;
        start += s * TAU;
        (a, start, c)
    }).collect();

    if matches!(theme, Theme::Win9x | Theme::Xp) {
        if theme == Theme::Win9x {
            cr.set_antialias(gtk::cairo::Antialias::None);
        }
        let (rx, ry, depth) = ((w * 0.46).min(h * 0.82), (h * 0.34).min(w * 0.22), h * 0.13);
        let top = cy - depth / 2.0;
        let slice = |cr: &Context, a: f64, b: f64, y: f64| {
            let _ = cr.save();
            cr.translate(cx, y);
            cr.scale(rx, ry);
            cr.move_to(0.0, 0.0);
            cr.arc(0.0, 0.0, 1.0, a, b);
            cr.close_path();
            let _ = cr.restore();
        };
        // Bok tortu: ten sam kształt przesunięty w dół, warstwa po warstwie, ciemniejszy.
        let mut dy = depth;
        while dy > 0.0 {
            for (a, b, c) in &arcs {
                slice(cr, *a, *b, top + dy);
                rgb(cr, shade(*c, -0.45));
                let _ = cr.fill();
            }
            dy -= 1.0;
        }
        for (a, b, c) in &arcs {
            slice(cr, *a, *b, top);
            if theme == Theme::Xp {
                let g = RadialGradient::new(cx - rx * 0.3, top - ry * 0.5, 0.0, cx, top, rx);
                let light = shade(*c, 0.4);
                g.add_color_stop_rgb(0.0, light.0, light.1, light.2);
                g.add_color_stop_rgb(1.0, c.0, c.1, c.2);
                let _ = cr.set_source(&g);
            } else {
                rgb(cr, *c);
            }
            let _ = cr.fill_preserve();
            rgb(cr, if theme == Theme::Win9x { (0.0, 0.0, 0.0) } else { shade(*c, -0.3) });
            cr.set_line_width(1.0);
            let _ = cr.stroke();
        }
        return;
    }

    let outer = (w.min(h) / 2.0) - 8.0;
    let thick = if theme == Theme::Aqua { outer * 0.34 } else { outer * 0.22 };
    let inner = outer - thick;
    let gap = if theme == Theme::Aqua { 0.0 } else { 0.035 };
    if theme == Theme::Crystal {
        // Poświata pod pierścieniem.
        let g = RadialGradient::new(cx, cy, inner * 0.3, cx, cy, outer + 8.0);
        g.add_color_stop_rgba(0.0, 0.21, 0.52, 0.89, 0.18);
        g.add_color_stop_rgba(1.0, 0.21, 0.52, 0.89, 0.0);
        let _ = cr.set_source(&g);
        cr.arc(cx, cy, outer + 8.0, 0.0, TAU);
        let _ = cr.fill();
    }
    for (a, b, c) in &arcs {
        cr.new_sub_path();
        cr.arc(cx, cy, outer, a + gap / 2.0, b - gap / 2.0);
        cr.arc_negative(cx, cy, inner, b - gap / 2.0, a + gap / 2.0);
        cr.close_path();
        surface(cr, theme, *c, cy - outer, outer * 2.0);
    }
    let (big, small, ink) = if theme == Theme::Aqua { (22.0, 11.0, INK) } else { (28.0, 12.0, (0.95, 0.95, 0.98)) };
    cr.select_font_face(font, gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Bold);
    for (text, size, y, alpha) in [(centre.0, big, cy + 3.0, 1.0), (centre.1, small, cy + 22.0, 0.65)] {
        cr.set_font_size(size);
        let width = cr.text_extents(text).map_or(0.0, |e| e.x_advance());
        cr.set_source_rgba(ink.0, ink.1, ink.2, alpha);
        cr.move_to(cx - width / 2.0, y);
        let _ = cr.show_text(text);
    }
}

/// Obrazek przy pytaniu „jak zainstalować”: dysk w rzucie izometrycznym i strzałka w dół.
pub fn install_art(cr: &Context, theme: Theme, w: f64, h: f64) {
    let (accent, body, line): (Rgb, Rgb, Rgb) = match theme {
        Theme::Crystal => ((0.21, 0.52, 0.89), (0.72, 0.75, 0.84), (0.10, 0.11, 0.16)),
        Theme::Aqua => ((0.95, 0.34, 0.81), (1.0, 0.97, 1.0), INK),
        Theme::Win9x => ((0.0, 0.0, 0.5), (0.80, 0.80, 0.80), (0.0, 0.0, 0.0)),
        Theme::Xp => ((0.02, 0.33, 0.84), (0.92, 0.93, 0.97), (0.14, 0.22, 0.45)),
    };
    let _ = cr.save();
    cr.translate(w / 2.0, h / 2.0);
    let k = (w / 260.0).min(h / 240.0);
    cr.scale(k, k);
    cr.set_line_join(gtk::cairo::LineJoin::Round);
    let width = if theme == Theme::Aqua { 3.5 } else { 1.8 };
    let poly = |cr: &Context, points: &[(f64, f64)], fill: Rgb| {
        cr.new_path();
        cr.move_to(points[0].0, points[0].1);
        for p in &points[1..] {
            cr.line_to(p.0, p.1);
        }
        cr.close_path();
        rgb(cr, fill);
        let _ = cr.fill_preserve();
        rgb(cr, line);
        cr.set_line_width(width);
        let _ = cr.stroke();
    };
    // Cień pod dyskiem.
    cr.new_path();
    for (x, y) in [(-118.0, 52.0), (4.0, 122.0), (126.0, 52.0), (4.0, -18.0)] {
        cr.line_to(x, y);
    }
    cr.close_path();
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.18);
    let _ = cr.fill();
    // Obudowa: góra, lewy i prawy bok.
    poly(cr, &[(-104.0, 26.0), (0.0, -34.0), (104.0, 26.0), (0.0, 86.0)], body);
    poly(cr, &[(-104.0, 26.0), (0.0, 86.0), (0.0, 116.0), (-104.0, 56.0)], shade(body, -0.18));
    poly(cr, &[(0.0, 86.0), (104.0, 26.0), (104.0, 56.0), (0.0, 116.0)], accent);
    // Talerz i śruby na wierzchu.
    let _ = cr.save();
    cr.translate(-4.0, 30.0);
    cr.scale(1.0, 0.56);
    for (r, c) in [(52.0, shade(body, -0.10)), (14.0, shade(body, 0.6))] {
        cr.new_path();
        cr.arc(0.0, 0.0, r, 0.0, TAU);
        rgb(cr, c);
        let _ = cr.fill_preserve();
        rgb(cr, line);
        cr.set_line_width(width);
        let _ = cr.stroke();
    }
    let _ = cr.restore();
    for (x, y) in [(-84.0, 27.0), (0.0, -22.0), (84.0, 27.0), (0.0, 74.0)] {
        cr.new_path();
        cr.arc(x, y, 3.5, 0.0, TAU);
        rgb(cr, shade(body, -0.35));
        let _ = cr.fill();
    }
    // Szczeliny na boku.
    for i in 0..2 {
        let dy = f64::from(i) * 11.0;
        poly(cr, &[(-90.0, 42.0 + dy), (-52.0, 64.0 + dy), (-52.0, 69.0 + dy), (-90.0, 47.0 + dy)], shade(body, -0.4));
    }
    // Strzałka w dół: to, co zaraz trafi na dysk.
    poly(cr, &[(-20.0, -108.0), (20.0, -108.0), (20.0, -40.0), (42.0, -40.0), (0.0, 8.0), (-42.0, -40.0), (-20.0, -40.0)], shade(accent, 0.12));
    poly(cr, &[(20.0, -108.0), (32.0, -101.0), (32.0, -42.0), (20.0, -40.0)], shade(accent, -0.25));
    // Iskierki.
    rgb(cr, accent);
    cr.set_line_width(3.0);
    for (x, y) in [(-96.0, -48.0), (86.0, -66.0), (108.0, -14.0), (-70.0, -90.0)] {
        for (dx, dy) in [(5.0, 0.0), (0.0, 5.0)] {
            cr.move_to(x - dx, y - dy);
            cr.line_to(x + dx, y + dy);
        }
        let _ = cr.stroke();
    }
    let _ = cr.restore();
}

#[cfg(test)]
mod tests {
    use super::slices;

    #[test]
    fn small_parts_stay_visible_and_the_pie_is_whole() {
        let s = slices(&[3.0, 9.0, 4.0, 900.0]);
        assert!(s[0] >= 0.04 && s[3] > 0.8);
        assert!((s.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert_eq!(slices(&[1.0, 1.0, 0.0, 0.0])[2], 0.0);
    }
}
