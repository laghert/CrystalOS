//! Konto, hasło i podgląd ekranu logowania.

use super::*;

/// Siła hasła w skali 0–5: długość i różnorodność znaków.
fn strength(password: &str) -> usize {
    let length = password.chars().count();
    if length == 0 {
        return 0;
    }
    let kinds = [
        password.chars().any(char::is_lowercase),
        password.chars().any(char::is_uppercase),
        password.chars().any(char::is_numeric),
        password.chars().any(|c| !c.is_alphanumeric()),
    ]
    .into_iter()
    .filter(|k| *k)
    .count();
    let score = usize::from(length >= 6) + usize::from(length >= 10) + usize::from(length >= 14) + kinds.saturating_sub(1);
    score.clamp(1, 5)
}

const STRENGTH: [&str; 6] = ["", "Bardzo słabe", "Słabe", "Może być", "Mocne", "Jak kryształ!"];

/// Aksel przy haśle: nie patrzy, a przy odsłoniętym zerka jednym okiem.
pub(super) fn peek(ui: &Ui, shown: bool) {
    if shown {
        say(ui, Mood::Peek, tr("No dobra, zerknę jednym okiem…"));
    } else {
        say(ui, Mood::Cover, tr("Nie patrzę!"));
    }
}

pub(super) fn account(ui: &Rc<Ui>) -> gtk::Box {
    let user = ui.cfg.borrow().user.clone();
    let body = column(10);
    body.add_css_class("c-account");

    let full = entry(&user.full_name, tr("np. Ola Nowak"));
    let login = entry(&user.name, "ola");
    let host = entry("crystal", "crystal");
    body.append(&field(tr("Jak masz na imię?"), "avatar-default-symbolic", "indigo", &full));
    body.append(&grid(2, [
        field(tr("Nazwa do logowania"), "system-users-symbolic", "blue", &login).upcast(),
        field(tr("Nazwa komputera"), "computer-symbolic", "slate", &host).upcast(),
    ]));

    let u = ui.clone();
    let password = secret(tr("Wymyśl hasło"), move |shown| peek(&u, shown));
    password.set_text(&user.password);
    let again = ui.password2.clone();
    again.set_text(&user.password);
    again.set_visibility(false);
    again.set_input_purpose(gtk::InputPurpose::Password);
    body.append(&grid(2, [
        field(tr("Hasło"), "system-lock-screen-symbolic", "purple", &password).upcast(),
        field(tr("Powtórz hasło"), "object-select-symbolic", "green", &again).upcast(),
    ]));

    // Pięć części paska i jedno zdanie, co z hasłem.
    let meter = row(5);
    let parts: Vec<gtk::Box> = (0..5).map(|_| gtk::Box::builder().css_classes(["c-part"]).hexpand(true).valign(gtk::Align::Center).build()).collect();
    for part in &parts {
        meter.append(part);
    }
    let verdict = gtk::Label::builder().width_chars(22).xalign(1.0).css_classes(["c-verdict"]).build();
    meter.append(&verdict);
    body.append(&meter);

    // Co poprawia hasło: ptaszki zapalają się w trakcie pisania.
    let needs: Vec<gtk::Label> = [tr("8 znaków"), tr("wielka litera"), tr("cyfra"), tr("znak specjalny")]
        .iter()
        .map(|t| gtk::Label::builder().label(format!("○  {}", tr(t))).hexpand(true).css_classes(["c-need"]).build())
        .collect();
    let checks = row(8);
    for need in &needs {
        checks.append(need);
    }
    body.append(&checks);

    // Instalator pisze układem „pl”, a wybrany działa dopiero w nowym systemie. Przy niemieckim
    // to inne litery w tych samych miejscach, więc hasło potem by nie pasowało.
    let hint = label(tr("Masz niemiecką klawiaturę: przed wpisaniem hasła naciśnij dwa razy Alt+Shift. Inaczej „y” i „z” się zamienią i po instalacji hasło nie będzie pasować."), "c-badge-warn");
    body.append(&hint);
    let u = ui.clone();
    body.connect_map(move |_| hint.set_visible(u.cfg.borrow().keyboard == "de"));

    let (u1, u2) = (ui.clone(), ui.clone());
    let admin = choice("security-high-symbolic", "orange", tr("Administrator"), tr("Może zmieniać system"), user.admin, None, move |v| u1.cfg.borrow_mut().user.admin = v);
    let autologin = choice("system-shutdown-symbolic", "pink", tr("Bez logowania"), tr("Start prosto na pulpit"), user.autologin, None, move |v| u2.cfg.borrow_mut().user.autologin = v);
    // Po włączeniu opis mówi, z czym to się wiąże.
    if let Some(note) = autologin.child().and_downcast::<gtk::Box>().and_then(|b| b.observe_children().item(2)).and_downcast::<gtk::Box>().and_then(|t| t.last_child()).and_downcast::<gtk::Label>() {
        autologin.connect_toggled(move |b| note.set_label(if b.is_active() { tr("Każdy przy komputerze zobaczy Twoje pliki") } else { tr("Start prosto na pulpit") }));
    }
    admin.set_vexpand(false);
    autologin.set_vexpand(false);
    body.append(&grid(2, [admin.upcast(), autologin.upcast()]));

    // Podgląd ekranu logowania z wpisanym imieniem; bierze całą resztę miejsca.
    let wall = gdk::Texture::from_bytes(&glib::Bytes::from_static(include_bytes!("../../assets/pulpit/1-pulpit.jpg"))).expect("wbudowany JPEG");
    let back = gtk::Picture::for_paintable(&wall);
    back.set_content_fit(gtk::ContentFit::Cover);
    back.set_can_shrink(true);
    let who = row(12);
    who.set_halign(gtk::Align::Center);
    who.set_valign(gtk::Align::Center);
    who.add_css_class("c-greeter");
    let initial = gtk::Label::builder().css_classes(["c-avatar"]).valign(gtk::Align::Center).build();
    let shown = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(28).css_classes(["c-greeter-name"]).build();
    let names = column(5);
    names.set_valign(gtk::Align::Center);
    names.append(&shown);
    let greeting = label(tr("Tak przywita Cię ekran logowania"), "c-greeter-note");
    greeting.set_wrap(false);
    names.append(&greeting);
    who.append(&initial);
    who.append(&names);
    let greeter = gtk::Overlay::builder().child(&back).overflow(gtk::Overflow::Hidden).css_classes(["c-preview", "c-login"]).vexpand(true).build();
    greeter.set_size_request(-1, 80);
    greeter.add_overlay(&who);
    body.append(&greeter);

    let u = ui.clone();
    let (p, a) = (password.clone(), again.clone());
    let review: Rc<dyn Fn()> = Rc::new(move || {
        let (first, second) = (p.text(), a.text());
        let score = strength(&first);
        for (i, part) in parts.iter().enumerate() {
            part.set_css_classes(if i >= score {
                &["c-part"]
            } else if score <= 2 {
                &["c-part", "on", "low"]
            } else if score == 3 {
                &["c-part", "on", "mid"]
            } else {
                &["c-part", "on", "high"]
            });
        }
        let (words, class) = if first.is_empty() {
            (String::new(), "")
        } else if second.is_empty() {
            (tr(STRENGTH[score]).to_string(), "")
        } else if first == second {
            (trf("{strength} • ✓ pasują", &[("strength", tr(STRENGTH[score]))]), "ok")
        } else {
            (tr("Hasła się różnią").to_string(), "bad")
        };
        verdict.set_label(&words);
        verdict.set_css_classes(&["c-verdict", class]);
        let met = [
            first.chars().count() >= 8,
            first.chars().any(char::is_uppercase),
            first.chars().any(char::is_numeric),
            first.chars().any(|c| !c.is_alphanumeric()),
        ];
        for ((need, ok), text) in needs.iter().zip(met).zip([tr("8 znaków"), tr("wielka litera"), tr("cyfra"), tr("znak specjalny")]) {
            need.set_label(&format!("{}  {}", if ok { "✓" } else { "○" }, tr(text)));
            need.set_css_classes(if ok { &["c-need", "ok"] } else { &["c-need"] });
        }
        u.cfg.borrow_mut().user.password = first.into();
    });
    review();

    let card = move |u: &Ui| {
        let cfg = u.cfg.borrow();
        u.zywy.set_card(&cfg.user.full_name, &cfg.user.name);
        let name = if cfg.user.full_name.trim().is_empty() { tr("Twoje imię") } else { cfg.user.full_name.trim() };
        shown.set_label(name);
        initial.set_label(&name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default());
    };
    let card = Rc::new(card);
    card(ui);
    // Nazwa konta podąża za imieniem, dopóki ktoś nie zmieni jej ręcznie.
    let suggested = RefCell::new(user.name.clone());
    let (u, login_field, card2) = (ui.clone(), login.clone(), card.clone());
    full.connect_changed(move |f| {
        set_error(&u, "");
        u.cfg.borrow_mut().user.full_name = f.text().into();
        if login_field.text() == suggested.borrow().as_str() {
            let new = system::username_from(&f.text());
            suggested.replace(new.clone());
            login_field.set_text(&new);
        }
        card2(&u);
    });
    let u = ui.clone();
    login.connect_changed(move |f| {
        set_error(&u, "");
        u.cfg.borrow_mut().user.name = f.text().into();
        card(&u);
    });
    let u = ui.clone();
    host.connect_changed(move |f| {
        set_error(&u, "");
        u.cfg.borrow_mut().hostname = f.text().into();
    });

    for field in [&full, &login, &host] {
        let focus = gtk::EventControllerFocus::new();
        let u = ui.clone();
        focus.connect_enter(move |_| {
            if u.page.get() == 2 {
                say(&u, Mood::Card, tr("Jak masz na imię?"));
            }
        });
        field.add_controller(focus);
    }
    for field in [&password, &again] {
        let (review, u, p) = (review.clone(), ui.clone(), password.clone());
        field.connect_changed(move |e| {
            set_error(&u, "");
            review();
            if u.page.get() != 2 || gtk::prelude::EntryExt::is_visible(e) {
                return;
            }
            // Ocena przychodzi w trakcie pisania, ale Aksel nadal nie patrzy.
            match strength(&p.text()) {
                0 => say(&u, Mood::Cover, tr("Nie patrzę!")),
                1..=2 => say(&u, Mood::Weak, tr("Trochę słabe. Dłuższe będzie lepsze.")),
                3 => say(&u, Mood::Cover, tr("Może być. Cyfra albo znak pomoże.")),
                _ => say(&u, Mood::Strong, tr("Mocne jak kryształ!")),
            }
        });
        let focus = gtk::EventControllerFocus::new();
        let (u, e) = (ui.clone(), field.clone());
        focus.connect_enter(move |_| {
            if u.page.get() == 2 {
                peek(&u, gtk::prelude::EntryExt::is_visible(&e));
            }
        });
        field.add_controller(focus);
    }
    // Tylko do zrzutów ekranu w trybie na sucho.
    if !ui.live && std::env::var_os("CRYSTALOS_FOCUS").is_some() {
        let p = password.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_secs(2), move || {
            p.grab_focus();
        });
    }
    body
}
