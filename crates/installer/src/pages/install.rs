//! Przebieg instalacji.

use super::*;
use crate::dialog::{self, Answer, Dialog};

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
    ui.tip_title.set_label(tr(title));
    ui.tip_body.set_label(tr(body));
}

/// Postęp w obu paskach, szacowany czas i etap na liście motywów retro.
fn progress(ui: &Ui, step: &str, fraction: f64, started: std::time::Instant) {
    for (label, bar) in [(&ui.step_label, &ui.bar), (&ui.side_step, &ui.side_bar)] {
        label.set_label(step);
        label.set_visible(true);
        bar.set_fraction(fraction);
        bar.set_visible(true);
    }
    let elapsed = started.elapsed().as_secs_f64();
    // Na samym początku nie ma z czego liczyć, więc nie zgadujemy.
    ui.eta.set_label(&if fraction >= 1.0 {
        tr("gotowe").to_string()
    } else if fraction < 0.05 || elapsed < 20.0 {
        tr("jeszcze liczę…").to_string()
    } else {
        trf("około {min} min", &[("min", &(elapsed * (1.0 - fraction) / fraction / 60.0).ceil().to_string())])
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
    let details = gtk::Expander::builder().label(tr("Szczegóły")).child(&scroll).build();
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
    let guard = guard(ui);
    let copy = gtk::Button::builder().label(tr("Kopiuj log")).css_classes(["c-button"]).build();
    let (u, text) = (ui.clone(), log.buffer());
    copy.connect_clicked(move |b| {
        u.win.clipboard().set_text(&text.text(&text.start_iter(), &text.end_iter(), false));
        b.set_label(tr("Skopiowano"));
    });
    let started = std::time::Instant::now();
    progress(ui, tr("Rozpoczynanie…"), 0.0, started);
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
        // Jeden znacznik, który zostaje na końcu; nowy na każdą linię zostawałby w buforze na zawsze.
        let end = log.buffer().create_mark(None, &log.buffer().end_iter(), false);
        move |line: &str| {
            let buffer = log.buffer();
            buffer.insert(&mut buffer.end_iter(), &format!("{line}\n"));
            // Środowisko instalatora żyje w pamięci RAM, więc dziennik nie rośnie bez końca.
            if buffer.line_count() > 5000
                && let Some(mut cut) = buffer.iter_at_line(1000)
            {
                buffer.delete(&mut buffer.start_iter(), &mut cut);
            }
            log.scroll_to_mark(&end, 0.0, false, 0.0, 1.0);
        }
    };
    let rx = if ui.live {
        let argv = ["sudo", "-n", "/usr/bin/crystal-install-backend", "--execute"].map(String::from);
        let json = serde_json::to_string(&*ui.cfg.borrow()).expect("serializacja konfiguracji");
        spawn(&argv, Some(json), &Cancel::default())
    } else {
        rehearse(ui)
    };
    let ui = ui.clone();
    let mut guard = Some(guard);
    gtk::glib::spawn_future_local(async move {
        let mut failed: Option<String> = None;
        let mut warnings = Vec::new();
        let mut stage = 0;
        while let Ok(ev) = rx.recv().await {
            match ev {
                Event::Line(line) => {
                    let v: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
                    match v["type"].as_str() {
                        Some("step") => {
                            let fraction = v["fraction"].as_f64().unwrap_or(0.0);
                            progress(&ui, &message(v["title"].as_str().unwrap_or("")), fraction, started);
                            // Pobieranie, potem cierpliwe czekanie, potem budowanie wieży.
                            let next = if fraction < 0.35 { 0 } else if fraction < 0.62 { 1 } else { 2 };
                            if next != stage {
                                stage = next;
                                if next == 1 {
                                    say(&ui, Mood::Wait, tr("Prosimy o cierpliwość. Poczekam z Tobą."));
                                } else {
                                    say(&ui, Mood::Tower, tr("Układam system, klocek po klocku."));
                                }
                            }
                        }
                        Some("log") => write(v["line"].as_str().unwrap_or("")),
                        Some("warning") => {
                            let text = v["message"].as_str().unwrap_or("").to_string();
                            write(&text);
                            warnings.push(text);
                        }
                        Some("error") => failed = v["message"].as_str().map(message),
                        Some("done") => {}
                        _ => write(&line),
                    }
                }
                Event::Exit(ok) => {
                    running.set(false);
                    if let Some(g) = guard.take() {
                        g.release(&ui);
                    }
                    if ok {
                        say(&ui, Mood::Happy, tr("Gotowe! Udało się."));
                        progress(&ui, if ui.live { tr("Gotowe! Wyjmij pendrive i uruchom ponownie.") } else { tr("Tryb na sucho zakończony: nic nie zostało zmienione.") }, 1.0, started);
                        ui.position.set(9.5);
                        // System działa, ale o niepełnym przeniesieniu plików trzeba powiedzieć.
                        for text in &warnings {
                            let note = label(&format!("⚠  {}", message(text)), "c-badge-warn");
                            holder.append(&note);
                        }
                        if !warnings.is_empty() {
                            details.set_expanded(true);
                        }
                        crate::ui::mark_phases(&ui);
                        let b = gtk::Button::builder().label(if ui.live { tr("Uruchom ponownie") } else { tr("Zamknij") }).css_classes(["c-button", "go"]).build();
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
                        say(&ui, Mood::Error, tr("Coś poszło nie tak. Zajrzyj w szczegóły."));
                        let message = failed.take().unwrap_or_else(|| tr("Nie udało się uruchomić instalatora.").into());
                        progress(&ui, &trf("Instalacja przerwana: {message}", &[("message", &message)]), 0.0, started);
                        ui.eta.set_label(tr("przerwano"));
                        write(&message);
                        details.set_expanded(true);
                        set_error(&ui, &message);
                        let b = gtk::Button::builder().label(tr("Wróć do podsumowania")).css_classes(["c-button"]).build();
                        let ui = ui.clone();
                        b.connect_clicked(move |_| show(&ui, 7));
                        buttons.append(&b);
                        buttons.append(&copy);
                    }
                }
            }
        }
    });
}

/// Tryb na sucho: te same kroki co prawdziwa instalacja, ale tylko na ekranie.
fn rehearse(ui: &Ui) -> async_channel::Receiver<Event> {
    let (tx, rx) = async_channel::unbounded();
    let plan = crystalos_core::plan::build(&ui.catalog, &ui.cfg.borrow(), &crystalos_core::plan::Options { source_image: None });
    let steps = match plan {
        Ok(steps) => steps,
        Err(message) => {
            let _ = tx.send_blocking(Event::Line(serde_json::json!({ "type": "error", "message": message }).to_string()));
            let _ = tx.send_blocking(Event::Exit(false));
            return rx;
        }
    };
    let total: u32 = steps.iter().map(|s| s.weight).sum();
    gtk::glib::spawn_future_local(async move {
        let mut done = 0;
        for step in steps {
            let line = serde_json::json!({ "type": "step", "title": step.title, "fraction": f64::from(done) / f64::from(total) });
            let _ = tx.send(Event::Line(line.to_string())).await;
            for action in &step.actions {
                let line = serde_json::json!({ "type": "log", "line": crystalos_core::plan::describe(action) });
                let _ = tx.send(Event::Line(line.to_string())).await;
            }
            done += step.weight;
            // Kroki trwają różnie długo, jak w prawdziwej instalacji; całość to około pół minuty.
            gtk::glib::timeout_future(std::time::Duration::from_millis(u64::from(30_000 * step.weight / total))).await;
        }
        let _ = tx.send(Event::Exit(true)).await;
    });
    rx
}

/// Na czas zapisu dysku: bez usypiania i bez przypadkowego zamknięcia okna.
struct Guard {
    cookie: u32,
    close: gtk::glib::SignalHandlerId,
    /// `systemd-inhibit` żyje, dopóki ma otwarte wejście, więc nie przeżyje instalatora.
    lock: Option<std::process::Child>,
    question: Rc<RefCell<Option<Dialog>>>,
}

impl Guard {
    fn release(self, ui: &Ui) {
        ui.win.disconnect(self.close);
        if let Some(dialog) = self.question.take() {
            dialog.close();
        }
        if let (Some(app), true) = (ui.win.application(), self.cookie != 0) {
            app.uninhibit(self.cookie);
        }
        if let Some(mut child) = self.lock {
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }
}

fn guard(ui: &Ui) -> Guard {
    let reason = tr("Trwa instalacja CrystalOS");
    let flags = gtk::ApplicationInhibitFlags::IDLE | gtk::ApplicationInhibitFlags::SUSPEND | gtk::ApplicationInhibitFlags::LOGOUT;
    let cookie = ui.win.application().map_or(0, |app| app.inhibit(Some(&ui.win), flags, Some(reason)));
    // Kiosk nie ma menedżera sesji, więc uśpienie i zamknięcie klapy blokuje logind.
    let lock = ui.live.then(|| {
        std::process::Command::new("systemd-inhibit")
            .args(["--what=idle:sleep:handle-lid-switch", "--why", reason, "cat"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .inspect_err(|e| eprintln!("systemd-inhibit: {e}"))
            .ok()
    });
    let question: Rc<RefCell<Option<Dialog>>> = Rc::default();
    let asked = question.clone();
    let close = ui.win.connect_close_request(move |win| {
        // Drugie kliknięcie „zamknij” nie dokłada drugiego okienka.
        if let Some(old) = asked.take() {
            old.close();
        }
        let window = win.clone();
        let answers = vec![
            Answer { label: tr("Instaluj dalej").into(), class: "go", run: Box::new(|| {}) },
            // `destroy` omija to pytanie.
            Answer { label: tr("Przerwij").into(), class: "danger", run: Box::new(move || window.destroy()) },
        ];
        let body = tr("Trwa zapis na dysku. Przerwanie może zostawić komputer bez działającego systemu.");
        asked.replace(dialog::ask(win, tr("Przerwać instalację?"), body, None, None, answers));
        gtk::glib::Propagation::Stop
    });
    Guard { cookie, close, lock: lock.flatten(), question }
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
