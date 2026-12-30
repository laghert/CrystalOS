//! Sieć: stan połączenia i lista Wi-Fi.

use super::*;
use crate::dialog::{self, Answer};

type Reload = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

pub(super) fn network(ui: &Rc<Ui>) -> gtk::Box {
    let body = column(10);
    let status = label("", "c-title");
    let (top, inside) = card(tr("Stan połączenia"), "network-wired-symbolic", "teal");
    inside.append(&status);
    // Powód nieudanego łączenia: osobno, bo odświeżanie listy nadpisuje stan połączenia.
    let problem = label("", "c-badge-warn");
    problem.set_visible(false);
    inside.append(&problem);
    inside.append(&label(tr("Kabel Ethernet łączy się sam. Wi-Fi wybierz z listy."), "c-note"));
    inside.add_css_class("c-pad");
    let list = column(8);
    let refresh = gtk::Button::builder().label(tr("Odśwież listę")).css_classes(["c-button"]).build();
    let hidden = gtk::Button::builder().label(tr("Ukryta sieć…")).css_classes(["c-button"]).halign(gtk::Align::End).hexpand(true).build();
    body.append(&top);
    // Lista sieci w karcie, która bierze cały środek ekranu.
    let (networks, inside) = card(tr("Sieci Wi-Fi"), "network-wireless-symbolic", "indigo");
    inside.add_css_class("c-pad");
    inside.set_vexpand(true);
    if let Some(head) = networks.first_child().and_downcast::<gtk::Box>() {
        if let Some(name) = head.last_child().and_downcast::<gtk::Label>() {
            name.set_wrap(false);
        }
        head.append(&hidden);
        head.append(&refresh);
    }
    list.set_vexpand(true);
    let scroll = gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).min_content_height(100).overlay_scrolling(false).build();
    inside.append(&scroll);
    networks.set_vexpand(true);
    body.append(&networks);
    // Pomoc dla kogoś, kto pierwszy raz podłącza komputer; wypełnia resztę ekranu.
    let help = |title: &str, icon: &str, colour: &str, steps: [&str; 3]| {
        let (help, inside) = card(tr(title), icon, colour);
        inside.add_css_class("c-pad");
        inside.set_spacing(6);
        for (i, step) in steps.iter().enumerate() {
            inside.append(&label(&format!("{}.  {}", i + 1, tr(step)), "c-point"));
        }
        help.upcast::<gtk::Widget>()
    };
    let guides = grid(2, [
        help(tr("Kablem"), "network-wired-symbolic", "blue", [tr("Włóż kabel do komputera i routera."), tr("Odczekaj kilka sekund."), tr("Kliknij „Odśwież listę”.")]),
        help(tr("Przez Wi-Fi"), "network-wireless-symbolic", "purple", [tr("Wybierz swoją sieć z listy."), tr("Wpisz hasło z naklejki na routerze."), tr("Poczekaj na napis „Połączono”.")]),
    ]);
    body.append(&guides);

    let again: Reload = Rc::default();
    let reload: Rc<dyn Fn()> = {
        let (status, problem, list, live, again, ui) = (status.clone(), problem.clone(), list.clone(), ui.live, again.clone(), ui.clone());
        // Numer ostatniego odświeżenia: starsza, wolniejsza odpowiedź nie nadpisuje nowszej.
        let latest = Rc::new(Cell::new(0u32));
        Rc::new(move || {
            let number = latest.get() + 1;
            latest.set(number);
            clear(&list);
            list.append(&spinner());
            status.set_label(tr("Sprawdzam połączenie…"));
            let (status, problem, list, again, ui, latest) = (status.clone(), problem.clone(), list.clone(), again.clone(), ui.clone(), latest.clone());
            gtk::glib::spawn_future_local(async move {
            let scan = gtk::gio::spawn_blocking(|| (system::connectivity(), system::wifi_list(), system::has_wifi())).await;
            let Ok((state, found, has_wifi)) = scan else { return };
            if latest.get() != number {
                return;
            }
            let online = state == "full";
            // Komunikat o błędzie łączenia jest ważniejszy niż stan sieci.
            status.set_label(tr(system::connectivity_text(&state)));
            if online {
                problem.set_visible(false);
            }
            clear(&list);
            if found.is_empty() {
                let (title, note) = if has_wifi {
                    (tr("Nie widać żadnych sieci Wi-Fi"), tr("Podejdź bliżej routera albo użyj kabla."))
                } else {
                    (tr("Nie znaleziono karty Wi-Fi"), tr("Podłącz komputer kablem do routera."))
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
                    let go = gtk::Button::builder().label(tr("Mam internet, idę dalej")).css_classes(["c-button"]).halign(gtk::Align::Center).build();
                    let ui = ui.clone();
                    go.connect_clicked(move |_| ui.next.emit_clicked());
                    empty.append(&go);
                }
                list.append(&empty);
            }
            for w in found {
                let note = format!("{}{}{}", trf("Sygnał {signal}%", &[("signal", &w.signal.to_string())]), if w.secured { tr(", zabezpieczona") } else { "" }, if w.active { tr(", połączona") } else { "" });
                let button = choice("network-wireless-symbolic", if w.active { "green" } else { "blue" }, &w.ssid, &note, w.active, None, |_| {});
                let (again, status, problem, ui) = (again.clone(), status.clone(), problem.clone(), ui.clone());
                button.connect_clicked(move |b| {
                    b.set_active(w.active);
                    if !live {
                        status.set_label(tr("Tryb na sucho: nie zmieniam połączeń"));
                        say(&ui, Mood::Listen, tr("Na sucho tylko udaję, że łączę."));
                        return;
                    }
                    connect_dialog(b, &w.ssid, w.secured, &status, &problem, again.borrow().clone());
                });
                list.append(&button);
            }
            });
        })
    };
    again.replace(Some(reload.clone()));
    let (u, s, p, r) = (ui.clone(), status.clone(), problem.clone(), reload.clone());
    hidden.connect_clicked(move |b| {
        if !u.live {
            s.set_label(tr("Tryb na sucho: nie zmieniam połączeń"));
            return;
        }
        hidden_dialog(b, &s, &p, r.clone());
    });
    let r = reload.clone();
    refresh.connect_clicked(move |_| r());
    body.connect_map(move |_| reload());
    body
}

fn clear(list: &gtk::Box) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

fn connect_dialog(parent: &gtk::ToggleButton, ssid: &str, secured: bool, status: &gtk::Label, problem: &gtk::Label, reload: Option<Rc<dyn Fn()>>) {
    let password = gtk::PasswordEntry::builder().show_peek_icon(true).activates_default(true).visible(secured).build();
    let shown = ssid.to_string();
    let (ssid, status, problem) = (ssid.to_string(), status.clone(), problem.clone());
    let entered = password.clone();
    let connect = move || {
        problem.set_visible(false);
        status.set_label(tr("Łączenie…"));
        let mut argv: Vec<String> = ["nmcli", "--wait", "30"].map(String::from).to_vec();
        if secured {
            argv.push("--ask".into());
        }
        argv.extend(["device", "wifi", "connect"].map(String::from));
        argv.push(ssid.clone());
        // Hasło idzie przez stdin, żeby nie było widać go na liście procesów.
        let stdin = secured.then(|| format!("{}\n", entered.text()));
        let rx = spawn(&argv, stdin, &Cancel::default());
        let (problem, reload, ssid) = (problem.clone(), reload.clone(), ssid.clone());
        gtk::glib::spawn_future_local(async move {
            while let Ok(ev) = rx.recv().await {
                if let Event::Exit(ok) = ev {
                    if !ok {
                        problem.set_label(tr("Nie udało się połączyć. Sprawdź hasło."));
                        problem.set_visible(true);
                        // Nieudany profil zostaje z błędnym hasłem, psuje kolejne próby i trafiłby
                        // do nowego systemu.
                        if secured {
                            let forget = ["nmcli", "connection", "delete", "id", ssid.as_str()].map(String::from);
                            let done = spawn(&forget, None, &Cancel::default());
                            while let Ok(ev) = done.recv().await {
                                if matches!(ev, Event::Exit(_)) {
                                    break;
                                }
                            }
                        }
                    }
                    if let Some(r) = &reload {
                        r();
                    }
                }
            }
        });
    };
    let answers = vec![
        Answer { label: tr("Anuluj").into(), class: "", run: Box::new(|| {}) },
        Answer { label: tr("Połącz").into(), class: "go", run: Box::new(connect) },
    ];
    let focus = secured.then(|| password.upcast_ref::<gtk::Widget>());
    let title = tr("Połączyć z siecią?");
    dialog::ask(parent, title, &shown, Some(password.upcast_ref()), focus, answers);
}

/// Sieć, która nie rozgłasza nazwy: trzeba ją wpisać. `device wifi connect … hidden yes` szuka jej
/// od razu po zleceniu skanu i często nie znajduje, więc zakładamy profil i go włączamy.
fn hidden_dialog(parent: &gtk::Button, status: &gtk::Label, problem: &gtk::Label, reload: Rc<dyn Fn()>) {
    let name = gtk::Entry::builder().placeholder_text(tr("Nazwa sieci")).activates_default(true).build();
    let password = gtk::PasswordEntry::builder().placeholder_text(tr("Hasło (puste, gdy sieć go nie ma)")).show_peek_icon(true).activates_default(true).build();
    let fields = column(8);
    fields.append(&name);
    fields.append(&password);
    let secret = password.clone();
    let (status, problem) = (status.clone(), problem.clone());
    let entry = name.clone();
    let connect = move || {
        let (ssid, password) = (entry.text().to_string(), secret.text().to_string());
        if ssid.is_empty() {
            return;
        }
        problem.set_visible(false);
        status.set_label(tr("Łączenie…"));
        let (problem, reload) = (problem.clone(), reload.clone());
        gtk::glib::spawn_future_local(async move {
            let uuid = std::fs::read_to_string("/proc/sys/kernel/random/uuid").unwrap_or_default().trim().to_string();
            let mut ok = false;
            // Sieć tylko z WPA3 nie przyjmie „wpa-psk”, więc po porażce próbujemy drugiego sposobu.
            let kinds: &[Option<&str>] = if password.is_empty() { &[None] } else { &[Some("wpa-psk"), Some("sae")] };
            for kind in kinds {
                ok = run(&hidden_profile(&uuid, &ssid, *kind), None).await
                    && run(&["nmcli", "--wait", "30", "--ask", "connection", "up", "uuid", &uuid].map(String::from), kind.map(|_| format!("{password}\n"))).await;
                if ok {
                    break;
                }
                run(&["nmcli", "connection", "delete", "uuid", &uuid].map(String::from), None).await;
            }
            if !ok {
                problem.set_label(tr("Nie udało się połączyć. Sprawdź nazwę i hasło."));
                problem.set_visible(true);
            }
            reload();
        });
    };
    let answers = vec![
        Answer { label: tr("Anuluj").into(), class: "", run: Box::new(|| {}) },
        Answer { label: tr("Połącz").into(), class: "go", run: Box::new(connect) },
    ];
    dialog::ask(parent, tr("Ukryta sieć"), "", Some(fields.upcast_ref()), Some(name.upcast_ref()), answers);
}

fn hidden_profile(uuid: &str, ssid: &str, key_mgmt: Option<&str>) -> Vec<String> {
    let mut argv: Vec<String> = ["nmcli", "connection", "add", "type", "wifi", "ifname", "*", "con-name", ssid, "ssid", ssid, "connection.uuid", uuid, "802-11-wireless.hidden", "yes"].map(String::from).to_vec();
    if let Some(kind) = key_mgmt {
        argv.extend(["wifi-sec.key-mgmt", kind].map(String::from));
    }
    argv
}

async fn run(argv: &[String], stdin: Option<String>) -> bool {
    let rx = spawn(argv, stdin, &Cancel::default());
    while let Ok(ev) = rx.recv().await {
        if let Event::Exit(ok) = ev {
            return ok;
        }
    }
    false
}
