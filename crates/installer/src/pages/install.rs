//! Przebieg instalacji.

use super::*;

/// Porady pokazywane w trakcie instalacji.
const TIPS: [(&str, &str); 5] = [
    ("Aktualizacje bez strachu", "System aktualizuje się w całości. Jeśli coś pójdzie źle, przy starcie wybierzesz poprzednią wersję."),
    ("Sklep LStore", "Kolejne aplikacje doinstalujesz jednym kliknięciem, bez szukania po stronach."),
    ("Programy z innych systemów", "Amethyst przyjmuje pliki .deb, .rpm, AppImage i .exe w jednym miejscu."),
    ("Szukaj wszystkiego", "Jeden pasek znajduje aplikacje, okna i muzykę, a przy okazji liczy."),
    ("Nie chcesz tylko czekać?", "Kliknij „Zagraj” albo pięć razy Aksela. Instalacja idzie dalej."),
];

fn show_tip(ui: &Ui, n: usize) {
    let (title, body) = TIPS[n % TIPS.len()];
    ui.tip_title.set_label(title);
    ui.tip_body.set_label(body);
}

/// Postęp w obu paskach, szacowany czas i etap na liście motywów retro.
fn progress(ui: &Ui, step: &str, fraction: f64, started: std::time::Instant) {
    for (label, bar) in [(&ui.step_label, &ui.bar), (&ui.side_step, &ui.side_bar)] {
        label.set_label(step);
        bar.set_fraction(fraction);
    }
    let elapsed = started.elapsed().as_secs_f64();
    // Na samym początku nie ma z czego liczyć, więc nie zgadujemy.
    ui.eta.set_label(&if fraction >= 1.0 {
        "gotowe".to_string()
    } else if fraction < 0.05 || elapsed < 20.0 {
        "jeszcze liczę…".to_string()
    } else {
        format!("około {} min", (elapsed * (1.0 - fraction) / fraction / 60.0).ceil())
    });
    ui.position.set(8.0 + fraction.min(0.999));
    crate::ui::mark_phases(ui);
}

pub fn install(ui: &Rc<Ui>) {
    let holder = ui.stack.child_by_name("8").and_downcast::<gtk::Box>().expect("strona instalacji");
    while let Some(child) = holder.first_child() {
        holder.remove(&child);
    }
    holder.add_css_class("c-page");
    holder.set_spacing(12);
    let log = gtk::TextView::builder().editable(false).monospace(true).wrap_mode(gtk::WrapMode::WordChar).css_classes(["c-log"]).build();
    let scroll = gtk::ScrolledWindow::builder().child(&log).min_content_height(130).vexpand(true).build();
    let details = gtk::Expander::builder().label("Szczegóły").child(&scroll).build();
    let buttons = row(12);
    let tips = column(6);
    tips.add_css_class("c-tips");
    for w in [&ui.tip_title, &ui.tip_body] {
        w.unparent_from_box();
        tips.append(w);
    }
    for w in [ui.step_label.upcast_ref::<gtk::Widget>(), ui.bar.upcast_ref(), ui.games.upcast_ref()] {
        w.unparent_from_box();
    }
    holder.append(&tips);
    holder.append(&ui.step_label);
    holder.append(&ui.bar);
    holder.append(&buttons);
    buttons.append(&ui.games);
    holder.append(&details);
    let started = std::time::Instant::now();
    progress(ui, "Rozpoczynanie…", 0.0, started);
    show_tip(ui, 0);
    let running = Rc::new(Cell::new(true));
    let (u, going, mut n) = (ui.clone(), running.clone(), 0);
    gtk::glib::timeout_add_local(std::time::Duration::from_secs(9), move || {
        if !going.get() {
            return gtk::glib::ControlFlow::Break;
        }
        n += 1;
        show_tip(&u, n);
        gtk::glib::ControlFlow::Continue
    });

    let write = {
        let log = log.clone();
        move |line: &str| {
            let buffer = log.buffer();
            buffer.insert(&mut buffer.end_iter(), &format!("{line}\n"));
            log.scroll_to_mark(&buffer.create_mark(None, &buffer.end_iter(), false), 0.0, false, 0.0, 1.0);
        }
    };
    let argv: Vec<String> = if ui.live {
        ["sudo", "-n", "/usr/bin/crystal-install-backend", "--execute"].map(String::from).to_vec()
    } else {
        let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("crystal-install-backend")));
        vec![exe.filter(|p| p.exists()).map_or("crystal-install-backend".into(), |p| p.display().to_string())]
    };
    let json = serde_json::to_string(&*ui.cfg.borrow()).expect("serializacja konfiguracji");
    let rx = spawn(&argv, Some(json), &Cancel::default());
    let ui = ui.clone();
    gtk::glib::spawn_future_local(async move {
        let mut failed: Option<String> = None;
        let mut stage = 0;
        while let Ok(ev) = rx.recv().await {
            match ev {
                Event::Line(line) => {
                    let v: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
                    match v["type"].as_str() {
                        Some("step") => {
                            let fraction = v["fraction"].as_f64().unwrap_or(0.0);
                            progress(&ui, v["title"].as_str().unwrap_or(""), fraction, started);
                            // Pobieranie, potem cierpliwe czekanie, potem budowanie wieży.
                            let next = if fraction < 0.35 { 0 } else if fraction < 0.62 { 1 } else { 2 };
                            if next != stage {
                                stage = next;
                                if next == 1 {
                                    say(&ui, Mood::Wait, "Prosimy o cierpliwość. Poczekam z Tobą.");
                                } else {
                                    say(&ui, Mood::Tower, "Układam system, klocek po klocku.");
                                }
                            }
                        }
                        Some("log") => write(v["line"].as_str().unwrap_or("")),
                        Some("error") => failed = v["message"].as_str().map(str::to_string),
                        Some("done") => {}
                        _ => write(&line),
                    }
                }
                Event::Exit(ok) => {
                    running.set(false);
                    if ok {
                        say(&ui, Mood::Happy, "Gotowe! Udało się.");
                        progress(&ui, if ui.live { "Gotowe! Wyjmij pendrive i uruchom ponownie." } else { "Tryb na sucho zakończony: nic nie zostało zmienione." }, 1.0, started);
                        ui.position.set(9.5);
                        crate::ui::mark_phases(&ui);
                        let b = gtk::Button::builder().label(if ui.live { "Uruchom ponownie" } else { "Zamknij" }).css_classes(["c-button", "go"]).build();
                        let ui = ui.clone();
                        b.connect_clicked(move |_| {
                            if ui.live {
                                let _ = std::process::Command::new("systemctl").arg("reboot").spawn();
                            } else {
                                ui.win.close();
                            }
                        });
                        buttons.append(&b);
                    } else {
                        say(&ui, Mood::Error, "Coś poszło nie tak. Zajrzyj w szczegóły.");
                        let message = failed.take().unwrap_or_else(|| "Nie udało się uruchomić instalatora.".into());
                        progress(&ui, &format!("Instalacja przerwana: {message}"), 0.0, started);
                        write(&message);
                        details.set_expanded(true);
                        set_error(&ui, &message);
                        let b = gtk::Button::builder().label("Wróć do podsumowania").css_classes(["c-button"]).build();
                        let ui = ui.clone();
                        b.connect_clicked(move |_| show(&ui, 7));
                        buttons.append(&b);
                    }
                }
            }
        }
    });
}

trait Unparent {
    fn unparent_from_box(&self);
}

impl<W: IsA<gtk::Widget>> Unparent for W {
    fn unparent_from_box(&self) {
        if let Some(parent) = self.parent().and_downcast::<gtk::Box>() {
            parent.remove(self.upcast_ref::<gtk::Widget>());
        }
    }
}
