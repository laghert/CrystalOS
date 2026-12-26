//! Sieć: stan połączenia i lista Wi-Fi.

use super::*;

type Reload = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

pub(super) fn network(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    let status = label("", "c-title");
    let (top, inside) = card("Stan połączenia", "network-wired-symbolic", "teal");
    inside.append(&status);
    inside.append(&label("Kabel Ethernet łączy się sam. Wi-Fi wybierz z listy.", "c-note"));
    inside.add_css_class("c-pad");
    let list = column(8);
    let refresh = gtk::Button::builder().label("Odśwież listę").css_classes(["c-button"]).halign(gtk::Align::End).hexpand(true).build();
    body.append(&top);
    // Lista sieci w karcie, która bierze cały środek ekranu.
    let (networks, inside) = card("Sieci Wi-Fi", "network-wireless-symbolic", "indigo");
    inside.add_css_class("c-pad");
    inside.set_vexpand(true);
    if let Some(head) = networks.first_child().and_downcast::<gtk::Box>() {
        if let Some(name) = head.last_child().and_downcast::<gtk::Label>() {
            name.set_wrap(false);
        }
        head.append(&refresh);
    }
    list.set_vexpand(true);
    let scroll = gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).min_content_height(100).overlay_scrolling(false).build();
    inside.append(&scroll);
    networks.set_vexpand(true);
    body.append(&networks);
    // Pomoc dla kogoś, kto pierwszy raz podłącza komputer; wypełnia resztę ekranu.
    let help = |title: &str, icon: &str, colour: &str, steps: [&str; 3]| {
        let (help, inside) = card(title, icon, colour);
        inside.add_css_class("c-pad");
        inside.set_spacing(6);
        for (i, step) in steps.iter().enumerate() {
            inside.append(&label(&format!("{}.  {step}", i + 1), "c-point"));
        }
        help.upcast::<gtk::Widget>()
    };
    let guides = grid(2, [
        help("Kablem", "network-wired-symbolic", "blue", ["Włóż kabel do komputera i routera.", "Odczekaj kilka sekund.", "Kliknij „Odśwież listę”."]),
        help("Przez Wi-Fi", "network-wireless-symbolic", "purple", ["Wybierz swoją sieć z listy.", "Wpisz hasło z naklejki na routerze.", "Poczekaj na napis „Połączono”."]),
    ]);
    body.append(&guides);

    let again: Reload = Rc::default();
    let reload: Rc<dyn Fn()> = {
        let (status, list, live, again, ui) = (status.clone(), list.clone(), ui.live, again.clone(), ui.clone());
        Rc::new(move || {
            let online = system::online();
            status.set_label(if online { "Połączono z internetem" } else { "Brak połączenia" });
            while let Some(child) = list.first_child() {
                list.remove(&child);
            }
            let found = system::wifi_list();
            if found.is_empty() {
                let (title, note) = if system::has_wifi() {
                    ("Nie widać żadnych sieci Wi-Fi", "Podejdź bliżej routera albo użyj kabla.")
                } else {
                    ("Nie znaleziono karty Wi-Fi", "Podłącz komputer kablem do routera.")
                };
                let empty = column(3);
                empty.set_valign(gtk::Align::Center);
                empty.set_vexpand(true);
                let icon = gtk::Image::from_icon_name("network-wireless-offline-symbolic");
                icon.set_pixel_size(32);
                empty.append(&icon);
                for (text, class) in [(title, "c-title"), (note, "c-note")] {
                    let l = label(text, class);
                    l.set_xalign(0.5);
                    l.set_justify(gtk::Justification::Center);
                    empty.append(&l);
                }
                if online {
                    let go = gtk::Button::builder().label("Mam internet, idę dalej").css_classes(["c-button"]).halign(gtk::Align::Center).build();
                    let ui = ui.clone();
                    go.connect_clicked(move |_| ui.next.emit_clicked());
                    empty.append(&go);
                }
                list.append(&empty);
            }
            for w in found {
                let note = format!("Sygnał {}%{}{}", w.signal, if w.secured { ", zabezpieczona" } else { "" }, if w.active { ", połączona" } else { "" });
                let button = choice("network-wireless-symbolic", if w.active { "green" } else { "blue" }, &w.ssid, &note, w.active, None, |_| {});
                let (again, status, ui) = (again.clone(), status.clone(), ui.clone());
                button.connect_clicked(move |b| {
                    b.set_active(w.active);
                    if !live {
                        status.set_label("Tryb na sucho: nie zmieniam połączeń");
                        say(&ui, Mood::Listen, "Na sucho tylko udaję, że łączę.");
                        return;
                    }
                    connect_dialog(b, &w.ssid, w.secured, &status, again.borrow().clone());
                });
                list.append(&button);
            }
        })
    };
    again.replace(Some(reload.clone()));
    let r = reload.clone();
    refresh.connect_clicked(move |_| r());
    body.connect_map(move |_| reload());
    body
}

fn connect_dialog(parent: &gtk::ToggleButton, ssid: &str, secured: bool, status: &gtk::Label, reload: Option<Rc<dyn Fn()>>) {
    let password = gtk::PasswordEntry::builder().show_peek_icon(true).activates_default(true).visible(secured).build();
    let dialog = adw::AlertDialog::new(Some("Połączyć z siecią?"), Some(ssid));
    dialog.set_extra_child(Some(&password));
    dialog.add_responses(&[("no", "Anuluj"), ("yes", "Połącz")]);
    dialog.set_default_response(Some("yes"));
    if secured {
        dialog.set_focus(Some(&password));
    }
    let (ssid, status) = (ssid.to_string(), status.clone());
    dialog.connect_response(Some("yes"), move |_, _| {
        status.set_label("Łączenie…");
        let mut argv: Vec<String> = ["nmcli", "--wait", "30"].map(String::from).to_vec();
        if secured {
            argv.push("--ask".into());
        }
        argv.extend(["device", "wifi", "connect"].map(String::from));
        argv.push(ssid.clone());
        // Hasło idzie przez stdin, żeby nie było widać go na liście procesów.
        let stdin = secured.then(|| format!("{}\n", password.text()));
        let rx = spawn(&argv, stdin, &Cancel::default());
        let (status, reload) = (status.clone(), reload.clone());
        gtk::glib::spawn_future_local(async move {
            while let Ok(ev) = rx.recv().await {
                if let Event::Exit(ok) = ev {
                    if let Some(r) = &reload {
                        r();
                    }
                    if !ok {
                        status.set_label("Nie udało się połączyć. Sprawdź hasło.");
                    }
                }
            }
        });
    });
    dialog.present(Some(parent));
}
