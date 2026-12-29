//! Dysk: cały albo ręcznie wskazane partycje.

use super::*;

const HOME_FS: [&str; 3] = ["btrfs", "ext4", "xfs"];

/// Stan formularza dysku; z niego składany jest `Disk` przy każdej zmianie.
#[derive(Default)]
struct DiskForm {
    device: String,
    efi: String,
    boot: String,
    root: String,
    home: String,
    format_efi: bool,
    home_fs: usize,
    format_home: bool,
    encrypt: bool,
    passphrase: String,
    swap_gb: u32,
}

fn apply_disk(ui: &Ui, f: &DiskForm, sizes: &[(String, u64)]) {
    let passphrase = f.encrypt.then(|| f.passphrase.clone());
    let size_of = |p: &str| sizes.iter().find(|s| s.0 == p).map_or(0, |s| s.1);
    let disk = if ui.advanced.get() {
        ui.disk_size_mb.set(size_of(&f.root));
        Disk::Manual {
            efi: f.efi.clone(),
            format_efi: f.format_efi,
            boot: f.boot.clone(),
            root: f.root.clone(),
            home: (!f.home.is_empty()).then(|| HomePartition { device: f.home.clone(), filesystem: HOME_FS[f.home_fs].into(), format: f.format_home }),
            passphrase,
            swap_gb: f.swap_gb,
        }
    } else {
        ui.disk_size_mb.set(size_of(&f.device));
        Disk::Auto { device: f.device.clone(), passphrase, swap_gb: f.swap_gb }
    };
    ui.cfg.borrow_mut().disk = disk;
}

/// Części dysku po instalacji: nazwa i rozmiar w GB.
fn layout(ui: &Ui, swap: u32) -> [(&'static str, f64, ()); 4] {
    let total = ui.disk_size_mb.get() as f64 / 1024.0;
    let swap = f64::from(swap);
    let used = estimate(&ui.catalog, &ui.cfg.borrow()).disk as f64 / 1024.0;
    [
        (tr("Rozruch"), 3.0, ()),
        (tr("System i programy"), used, ()),
        (tr("Pamięć wymiany"), swap, ()),
        (tr("Wolne na pliki"), (total - used - swap - 3.0).max(0.0), ()),
    ]
}

/// „Tak będzie wyglądał dysk”: wykres w stylu motywu i legenda z rozmiarami.
fn disk_picture(ui: &Rc<Ui>, form: &Rc<RefCell<DiskForm>>) -> (gtk::Box, Rc<dyn Fn()>) {
    let area = gtk::DrawingArea::builder().content_width(260).content_height(190).vexpand(true).halign(gtk::Align::Center).build();
    area.set_accessible_role(gtk::AccessibleRole::Presentation);
    let (u, f) = (ui.clone(), form.clone());
    area.set_draw_func(move |area, cr, w, h| {
        let parts = layout(&u, f.borrow().swap_gb).map(|p| p.1);
        // W środku pierścienia bez części dziesiętnych, żeby liczba się mieściła.
        let total = format!("{} GB", u.disk_size_mb.get() / 1024);
        let font = area.pango_context().font_description().and_then(|d| d.family()).map_or_else(|| "Sans".to_string(), |s| s.to_string());
        let font = font.split(',').next().unwrap_or("Sans").to_string();
        rysunki::chart(cr, u.theme.get(), f64::from(w), f64::from(h), &parts, (&total, tr("cały dysk")), &font);
    });
    let legend = column(6);
    let lines: Vec<(gtk::Label, gtk::DrawingArea)> = (0..4).map(|i| {
        let line = row(9);
        let swatch = gtk::DrawingArea::builder().content_width(14).content_height(14).valign(gtk::Align::Center).build();
        let u = ui.clone();
        swatch.set_draw_func(move |_, cr, w, h| {
            let c = rysunki::palette(u.theme.get())[i];
            cr.set_source_rgb(c.0, c.1, c.2);
            cr.rectangle(0.0, 0.0, f64::from(w), f64::from(h));
            let _ = cr.fill_preserve();
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.45);
            cr.set_line_width(2.0);
            let _ = cr.stroke();
        });
        let name = label(layout(ui, 4)[i].0, "c-legend");
        name.set_hexpand(true);
        let size = label("", "c-title");
        size.set_wrap(false);
        line.append(&swatch);
        line.append(&name);
        line.append(&size);
        legend.append(&line);
        (size, swatch)
    }).collect();
    let body = column(12);
    body.append(&area);
    body.append(&legend);
    let (u, f) = (ui.clone(), form.clone());
    let refresh: Rc<dyn Fn()> = Rc::new(move || {
        for ((size, swatch), (_, gb, _)) in lines.iter().zip(layout(&u, f.borrow().swap_gb)) {
            size.set_label(&format!("{gb:.0} GB"));
            swatch.queue_draw();
        }
        area.queue_draw();
    });
    (body, refresh)
}

/// Ikona dysku z zestawu Chicago95, powiększona bez wygładzania.
fn icon_drive(cr: &gtk::cairo::Context, medium: &str) {
    let bytes: &'static [u8] = match medium {
        "USB" => include_bytes!("../../assets/win98/drive-harddisk-usb.png"),
        "NVMe" | "SSD" => include_bytes!("../../assets/win98/drive-harddisk-solidstate.png"),
        _ => include_bytes!("../../assets/win98/drive-harddisk.png"),
    };
    let texture = gtk::gdk::Texture::from_bytes(&gtk::glib::Bytes::from_static(bytes)).expect("wbudowany PNG");
    let (w, h) = (texture.width(), texture.height());
    let Ok(mut surface) = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, w, h) else { return };
    let stride = surface.stride() as usize;
    if let Ok(mut data) = surface.data() {
        texture.download(&mut data, stride);
    }
    cr.scale(48.0 / f64::from(w), 48.0 / f64::from(h));
    if cr.set_source_surface(&surface, 4.0, 4.0).is_ok() {
        cr.source().set_filter(gtk::cairo::Filter::Nearest);
        let _ = cr.paint();
    }
}

/// Rysunek nośnika na karcie dysku.
fn drive_art(ui: &Rc<Ui>, medium: &'static str) -> gtk::DrawingArea {
    let art = gtk::DrawingArea::builder().content_width(56).content_height(56).valign(gtk::Align::Center).build();
    art.set_accessible_role(gtk::AccessibleRole::Presentation);
    let u = ui.clone();
    art.set_draw_func(move |_, cr, _, _| {
        if u.theme.get() == Theme::Win9x {
            icon_drive(cr, medium);
        } else {
            rysunki::drive(cr, u.theme.get(), medium);
        }
    });
    art
}

/// Wiersz trybu ręcznego: co to za partycja, lista i ewentualne formatowanie.
fn role(title: &str, hint: &str, drop: &gtk::DropDown, extra: Option<&gtk::Widget>) -> gtk::Box {
    let line = row(12);
    line.add_css_class("c-line");
    let texts = column(1);
    texts.set_size_request(230, -1);
    texts.append(&label(title, "c-title"));
    texts.append(&label(hint, "c-note"));
    line.append(&texts);
    drop.set_hexpand(true);
    drop.set_valign(gtk::Align::Center);
    drop.update_property(&[gtk::accessible::Property::Label(title)]);
    line.append(drop);
    if let Some(e) = extra {
        line.append(e);
    }
    line
}

pub(super) fn disk(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    let form = Rc::new(RefCell::new(DiskForm { swap_gb: 4, ..DiskForm::default() }));
    let sizes: Rc<RefCell<Vec<(String, u64)>>> = Rc::default();
    let (picture, redraw) = disk_picture(ui, &form);
    let warning = label("", "c-badge-warn");
    let models: Rc<RefCell<Vec<(String, String)>>> = Rc::default();
    let apply: Rc<dyn Fn()> = {
        let models = models.clone();
        let (ui, form, sizes, redraw) = (ui.clone(), form.clone(), sizes.clone(), redraw.clone());
        let warning = warning.clone();
        Rc::new(move || {
            apply_disk(&ui, &form.borrow(), &sizes.borrow());
            let device = form.borrow().device.clone();
            ui.disk_name.replace(models.borrow().iter().find(|m| m.0 == device).map(|m| m.1.clone()).unwrap_or_default());
            warning.set_label(&trf("⚠  Wszystko z dysku {device} zostanie skasowane. Sprawdź, czy to ten.", &[("device", &device)]));
            warning.set_visible(!device.is_empty());
            redraw();
        })
    };

    let simple = column(10);
    let manual = column(10);
    manual.set_visible(false);

    // --- Krok pierwszy: jak instalować (jak w Ubuntu: dwie odpowiedzi i nic więcej) ---
    let option = |title: &str, note: &str, points: [&str; 2], parts: &[(&str, &str, bool)]| {
        let texts = column(3);
        texts.set_valign(gtk::Align::Center);
        texts.set_hexpand(true);
        texts.set_margin_start(10);
        texts.append(&label(title, "c-option-title"));
        texts.append(&label(note, "c-option-note"));
        for point in points {
            texts.append(&label(&format!("•  {point}"), "c-point"));
        }
        // Pasek dysku: co na nim będzie. Szerokie części rosną razem z kartą.
        let bar = row(2);
        bar.add_css_class("c-bar");
        bar.set_margin_top(8);
        for (text, colour, wide) in parts {
            let part = gtk::Label::builder().label(*text).hexpand(*wide).css_classes(["c-seg", colour]).build();
            bar.append(&part);
        }
        texts.append(&bar);
        let button = gtk::CheckButton::builder().child(&texts).css_classes(["c-option"]).build();
        button.update_property(&[gtk::accessible::Property::Label(title)]);
        button
    };
    let whole = option(tr("Wyczyść dysk i zainstaluj CrystalOS"), tr("Zacznij od zera na wybranym dysku. Zalecane."), [tr("Z wybranego dysku znikną wszystkie pliki"), tr("Pozostałe dyski zostają nietknięte")], &[(tr("Rozruch"), "slate", false), (tr("CrystalOS i Twoje pliki"), "blue", true)]);
    let by_hand = option(tr("Instalacja ręczna"), tr("Dla zaawansowanych, np. obok Windowsa."), [tr("Sam wskazujesz partycje: EFI, /boot i Btrfs"), tr("Inne systemy mogą zostać")], &[("Windows", "slate", true), ("CrystalOS", "blue", true), (tr("Dane"), "green", true)]);
    by_hand.set_group(Some(&whole));
    whole.set_active(true);

    let advanced = gtk::Button::builder().label(tr("Funkcje zaawansowane…")).css_classes(["c-button"]).build();
    let chosen = label(tr("Nic nie wybrano"), "c-option-note");
    chosen.set_valign(gtk::Align::Center);
    let advanced_row = row(14);
    advanced_row.set_margin_start(34);
    advanced_row.append(&advanced);
    advanced_row.append(&chosen);
    let revealer = gtk::Revealer::builder().transition_duration(180).build();
    let r = revealer.clone();
    advanced.connect_clicked(move |_| r.set_reveal_child(!r.reveals_child()));

    let answers = column(10);
    answers.set_hexpand(true);
    answers.set_valign(gtk::Align::Fill);
    whole.set_vexpand(true);
    by_hand.set_vexpand(true);
    answers.append(&whole);
    answers.append(&advanced_row);
    answers.append(&revealer);
    answers.append(&by_hand);

    let art = ui.disk_art.clone();
    art.set_content_width(280);
    art.set_content_height(260);
    art.set_valign(gtk::Align::Center);
    art.set_accessible_role(gtk::AccessibleRole::Presentation);
    let u = ui.clone();
    art.set_draw_func(move |_, cr, w, h| rysunki::install_art(cr, u.theme.get(), f64::from(w), f64::from(h)));
    let how = row(24);
    how.append(&art);
    how.append(&answers);

    let (u, a, m, s) = (ui.clone(), apply.clone(), manual.clone(), simple.clone());
    by_hand.connect_toggled(move |b| {
        let manual_mode = b.is_active();
        u.advanced.set(manual_mode);
        m.set_visible(manual_mode);
        s.set_visible(!manual_mode);
        a();
    });

    // --- Cały dysk: po lewej wybór, po prawej skutek ---
    let left = column(8);
    left.set_hexpand(true);
    let disks_box = column(4);
    disks_box.add_css_class("c-list");
    left.append(&disks_box);
    let after = column(10);
    after.add_css_class("c-panel");
    after.set_size_request(330, -1);
    after.set_hexpand(false);
    after.set_valign(gtk::Align::Fill);
    after.set_vexpand(true);
    after.set_visible(false);
    after.append(&label(tr("Po instalacji"), "c-section"));
    after.append(&picture);
    let columns = row(16);
    columns.append(&left);
    columns.append(&after);
    columns.set_vexpand(true);
    simple.set_vexpand(true);
    simple.append(&columns);
    simple.append(&warning);

    // --- Ręcznie ---
    let (first_step, inside) = card(tr("Krok 1: przygotuj partycje"), "applications-system-symbolic", "slate");
    inside.add_css_class("c-pad");
    inside.set_spacing(8);
    inside.append(&label(tr("Zmniejsz albo utwórz partycje w narzędziu dysków. Gdy je zamkniesz, lista poniżej się odświeży."), "c-note"));
    let tools = gtk::Button::builder().label(tr("Otwórz narzędzie dysków")).css_classes(["c-button"]).halign(gtk::Align::Start).build();
    inside.append(&tools);
    manual.append(&first_step);

    let parts_drop: Vec<gtk::DropDown> = (0..4)
        .map(|i| {
            let (f, a) = (form.clone(), apply.clone());
            let drop = gtk::DropDown::from_strings(&[tr("— nie wybrano —")]);
            drop.add_css_class("c-drop");
            drop.connect_selected_notify(move |r| {
                let path = r.selected_item().and_downcast::<gtk::StringObject>()
                    .map(|o| o.string().split_whitespace().next().unwrap_or("").to_string())
                    .filter(|p| p.starts_with("/dev/"))
                    .unwrap_or_default();
                {
                    let mut f = f.borrow_mut();
                    let field = match i {
                        0 => &mut f.efi,
                        1 => &mut f.boot,
                        2 => &mut f.root,
                        _ => &mut f.home,
                    };
                    *field = path;
                }
                a();
            });
            drop
        })
        .collect();
    let format_box = |title: &str, set: Box<dyn Fn(bool)>| {
        let check = gtk::CheckButton::builder().label(title).valign(gtk::Align::Center).build();
        check.connect_toggled(move |c| set(c.is_active()));
        check.upcast::<gtk::Widget>()
    };
    let (f, a) = (form.clone(), apply.clone());
    let efi_format = format_box(tr("Sformatuj"), Box::new(move |v| {
        f.borrow_mut().format_efi = v;
        a();
    }));
    efi_format.set_tooltip_text(Some(tr("Bez zaznaczenia inne systemy zostają")));
    let home_extra = row(8);
    let (f, a) = (form.clone(), apply.clone());
    let home_fs = dropdown(&HOME_FS, 0, move |i| {
        f.borrow_mut().home_fs = i;
        a();
    });
    home_fs.set_hexpand(false);
    let (f, a) = (form.clone(), apply.clone());
    home_extra.append(&home_fs);
    home_extra.append(&format_box(tr("Sformatuj"), Box::new(move |v| {
        f.borrow_mut().format_home = v;
        a();
    })));
    let (second_step, inside) = card(tr("Krok 2: wskaż, do czego służy która"), "view-list-symbolic", "blue");
    inside.append(&role(tr("Rozruch (EFI)"), tr("FAT32, zwykle ok. 500 MB"), &parts_drop[0], Some(&efi_format)));
    inside.append(&role("/boot", tr("Min. 1 GB. Zostanie sformatowana"), &parts_drop[1], None));
    inside.append(&role(tr("System"), tr("Btrfs. Zostanie sformatowana"), &parts_drop[2], None));
    inside.append(&role(tr("Twoje pliki"), tr("Opcjonalnie, osobna partycja"), &parts_drop[3], Some(home_extra.upcast_ref())));
    manual.append(&second_step);

    // --- Funkcje zaawansowane: szyfrowanie i pamięć wymiany ---
    let extras = column(8);
    extras.add_css_class("c-extras");
    let (f, a, u) = (form.clone(), apply.clone(), ui.clone());
    let pass = secret(tr("Hasło szyfrowania, min. 8 znaków"), move |shown| peek(&u, shown));
    let pass_field = field(tr("Hasło szyfrowania"), "system-lock-screen-symbolic", "purple", &pass);
    pass_field.set_visible(false);
    let (f2, a2) = (f.clone(), a.clone());
    pass.connect_changed(move |r| {
        f2.borrow_mut().passphrase = r.text().into();
        a2();
    });
    let encrypt = gtk::CheckButton::builder().label(tr("Zaszyfruj dysk (hasło przy każdym uruchomieniu)")).build();
    let swap = gtk::SpinButton::with_range(0.0, 64.0, 1.0);
    swap.set_value(4.0);
    swap.add_css_class("c-spin");
    // Krótkie streszczenie obok przycisku, żeby było widać, co jest włączone.
    let summarise: Rc<dyn Fn()> = {
        let (form, chosen) = (form.clone(), chosen.clone());
        Rc::new(move || {
            let f = form.borrow();
            let mut parts = Vec::new();
            if f.encrypt {
                parts.push(tr("szyfrowanie").to_string());
            }
            if f.swap_gb != 4 {
                parts.push(trf("wymiana {size} GB", &[("size", &f.swap_gb.to_string())]));
            }
            chosen.set_label(&if parts.is_empty() { tr("Nic nie wybrano").to_string() } else { trf("Wybrane: {list}", &[("list", &parts.join(", "))]) });
        })
    };
    let (p2, u, s) = (pass_field.clone(), ui.clone(), summarise.clone());
    encrypt.connect_toggled(move |c| {
        f.borrow_mut().encrypt = c.is_active();
        p2.set_visible(c.is_active());
        a();
        s();
        if c.is_active() {
            say(&u, Mood::Cover, tr("Zamknę wszystko na klucz."));
        }
    });
    let (f, a, s) = (form.clone(), apply.clone(), summarise.clone());
    swap.connect_value_changed(move |r| {
        f.borrow_mut().swap_gb = r.value() as u32;
        a();
        s();
    });
    let swap_row = row(10);
    swap_row.append(&label(tr("Pamięć wymiany (GB)"), "c-option-note"));
    swap_row.append(&swap);
    extras.append(&encrypt);
    extras.append(&pass_field);
    extras.append(&swap_row);
    extras.set_margin_start(34);
    revealer.set_child(Some(&extras));

    // Dwa kroki na jednej stronie; „Dalej” i „Wstecz” przełączają między nimi.
    let where_ = column(10);
    where_.append(&simple);
    where_.append(&manual);
    ui.disk_steps.add_named(&how, Some("how"));
    ui.disk_steps.add_named(&where_, Some("where"));
    ui.files_box.set_vexpand(true);
    ui.disk_steps.add_named(&ui.files_box, Some("files"));
    ui.disk_steps.set_vhomogeneous(false);
    body.append(&ui.disk_steps);

    let reload: Rc<dyn Fn()> = {
        let models = models.clone();
        let (disks_box, parts_drop, sizes, form, apply, ui) = (disks_box.clone(), parts_drop.clone(), sizes.clone(), form.clone(), apply.clone(), ui.clone());
        let after = after.clone();
        Rc::new(move || {
            while let Some(child) = disks_box.first_child() {
                disks_box.remove(&child);
            }
            disks_box.append(&spinner());
            let (disks_box, parts_drop, sizes, form, apply, ui, models, after) = (disks_box.clone(), parts_drop.clone(), sizes.clone(), form.clone(), apply.clone(), ui.clone(), models.clone(), after.clone());
            gtk::glib::spawn_future_local(async move {
            let scan = gtk::gio::spawn_blocking(|| (system::block_devices("disk"), system::block_devices("part"))).await;
            let Ok((mut disks, parts)) = scan else { return };
            // Pierwszy dysk jest zaznaczony od razu, a pendrive czy dysk USB z danymi nie
            // powinien być tym, który skasuje się przez samo klikanie „Dalej”.
            disks.sort_by_key(|d| d.medium == "USB");
            // Na sucho zwykle wszystkie dyski są w użyciu, a ekran warto obejrzeć.
            if disks.is_empty() && !ui.live {
                disks = system::example_disks();
            }
            *sizes.borrow_mut() = disks.iter().chain(&parts).map(|d| (d.path.clone(), d.size_mb)).collect();
            *models.borrow_mut() = disks.iter().map(|d| (d.path.clone(), d.model.clone())).collect();
            after.set_visible(!disks.is_empty());
            while let Some(child) = disks_box.first_child() {
                disks_box.remove(&child);
            }
            if disks.is_empty() {
                disks_box.append(&label(tr("Nie widzę żadnego wolnego dysku. Jeśli dysk jest w komputerze, sprawdź w ustawieniach BIOS/UEFI, czy kontroler działa w trybie AHCI (nie „RAID” ani „Intel RST”)."), "c-subtitle"));
            }
            form.borrow_mut().device = disks.first().map(|d| d.path.clone()).unwrap_or_default();
            let mut first: Option<gtk::ToggleButton> = None;
            for (i, d) in disks.iter().enumerate() {
                let (f, a, u, path) = (form.clone(), apply.clone(), ui.clone(), d.path.clone());
                // Pełna nazwa dysku: pomyłka kasuje dane, więc nie może być ucięta.
                let title = if d.model.is_empty() { d.path.clone() } else { d.model.clone() };
                let note = format!("{}  •  {}  •  {}\n{}", size(d.size_mb), tr(d.medium), d.path, d.contents);
                let tile = choice_with(&drive_art(&ui, d.medium), &title, &note, i == 0, first.as_ref(), move |on| {
                    if on {
                        f.borrow_mut().device = path.clone();
                        a();
                        say(&u, Mood::Measure, tr("Ten? Zmierzę go jeszcze raz."));
                    }
                });
                first.get_or_insert_with(|| tile.clone());
                disks_box.append(&tile);
            }
            let mut names = vec![tr("— nie wybrano —")];
            names.extend(parts.iter().map(|d| d.label.as_str()));
            for drop in &parts_drop {
                drop.set_model(Some(&gtk::StringList::new(&names)));
            }
            {
                let mut f = form.borrow_mut();
                f.efi.clear();
                f.boot.clear();
                f.root.clear();
                f.home.clear();
            }
            apply();
            // Dopiero po liście dysków: szukanie montuje partycje na chwilę.
            super::files::rescan(&ui);
            });
        })
    };
    let r = reload.clone();
    tools.connect_clicked(move |_| {
        let rx = spawn(&["gnome-disks".to_string()], None, &Cancel::default());
        let r = r.clone();
        gtk::glib::spawn_future_local(async move {
            while let Ok(ev) = rx.recv().await {
                if matches!(ev, Event::Exit(_)) {
                    r();
                }
            }
        });
    });

    let mapped = Cell::new(false);
    body.connect_map(move |_| {
        if !mapped.replace(true) {
            reload();
        }
    });
    body
}
