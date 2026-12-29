//! Wspólne elementy GTK: widok postępu i uruchamianie poleceń w tle.

#[cfg(feature = "adwaita")]
pub mod theme;

use gtk::prelude::*;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

pub enum Event {
    Line(String),
    Exit(bool),
}

/// Uchwyt pozwalający przerwać działające polecenie.
#[derive(Clone, Default)]
pub struct Cancel(Arc<Mutex<Running>>);

#[derive(Default)]
struct Running {
    cancelled: bool,
    pid: Option<u32>,
}

fn terminate(pid: u32) {
    // Cała grupa procesów, żeby nie zostały osierocone dzieci (podman, flatpak).
    let _ = Command::new("kill").args(["-TERM", "--", &format!("-{pid}")]).status();
}

impl Cancel {
    pub fn cancel(&self) {
        let pid = {
            let mut running = self.0.lock().expect("mutex");
            running.cancelled = true;
            running.pid.take()
        };
        if let Some(pid) = pid {
            terminate(pid);
        }
    }
}

/// Uruchamia polecenie bez powłoki; stdout i stderr wracają linia po linii.
pub fn spawn(argv: &[String], stdin: Option<String>, cancel: &Cancel) -> async_channel::Receiver<Event> {
    let (tx, rx) = async_channel::unbounded();
    let argv = argv.to_vec();
    let cancel = cancel.clone();
    std::thread::spawn(move || {
        if cancel.0.lock().expect("mutex").cancelled {
            let _ = tx.send_blocking(Event::Exit(false));
            return;
        }
        let ok = match child(&argv, stdin.is_some()) {
            Err(e) => {
                let _ = tx.send_blocking(Event::Line(format!("{}: {e}", argv[0])));
                false
            }
            Ok(mut c) => {
                {
                    // Anulowanie mogło przyjść między sprawdzeniem a startem procesu.
                    let mut running = cancel.0.lock().expect("mutex");
                    if running.cancelled {
                        terminate(c.id());
                    } else {
                        running.pid = Some(c.id());
                    }
                }
                if let (Some(data), Some(mut pipe)) = (stdin, c.stdin.take()) {
                    let _ = pipe.write_all(data.as_bytes());
                }
                let err = c.stderr.take().expect("piped");
                let tx2 = tx.clone();
                let t = std::thread::spawn(move || {
                    for l in BufReader::new(err).lines().map_while(Result::ok) {
                        let _ = tx2.send_blocking(Event::Line(l));
                    }
                });
                for l in BufReader::new(c.stdout.take().expect("piped")).lines().map_while(Result::ok) {
                    let _ = tx.send_blocking(Event::Line(l));
                }
                let status = c.wait();
                let _ = t.join();
                cancel.0.lock().expect("mutex").pid = None;
                status.is_ok_and(|s| s.success())
            }
        };
        let _ = tx.send_blocking(Event::Exit(ok));
    });
    rx
}

fn child(argv: &[String], stdin: bool) -> std::io::Result<Child> {
    use std::os::unix::process::CommandExt;
    Command::new(&argv[0])
        .args(&argv[1..])
        .process_group(0)
        .stdin(if stdin { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
}

/// Tytuł, pasek postępu i zwijany dziennik.
#[derive(Clone)]
pub struct TaskView {
    pub root: gtk::Box,
    title: gtk::Label,
    bar: gtk::ProgressBar,
    log: gtk::TextView,
    details: gtk::Expander,
}

impl TaskView {
    pub fn new() -> TaskView {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 16);
        root.set_valign(gtk::Align::Center);
        let title = gtk::Label::builder().wrap(true).css_classes(["title-2"]).build();
        let bar = gtk::ProgressBar::builder().show_text(true).css_classes(["crystal-progress"]).build();
        let log = gtk::TextView::builder()
            .editable(false)
            .monospace(true)
            .wrap_mode(gtk::WrapMode::WordChar)
            .build();
        let scroll = gtk::ScrolledWindow::builder().child(&log).min_content_height(240).build();
        scroll.add_css_class("card");
        let details = gtk::Expander::builder().label("Szczegóły").child(&scroll).build();
        root.append(&title);
        root.append(&bar);
        root.append(&details);
        TaskView { root, title, bar, log, details }
    }

    /// Po błędzie dziennik ma być od razu widoczny.
    pub fn show_log(&self) {
        self.details.set_expanded(true);
    }

    pub fn set_step(&self, title: &str, fraction: f64) {
        self.title.set_label(title);
        self.bar.set_fraction(fraction.clamp(0.0, 1.0));
    }

    pub fn log(&self, line: &str) {
        let buf = self.log.buffer();
        let mut end = buf.end_iter();
        buf.insert(&mut end, line);
        buf.insert(&mut end, "\n");
        // Dziennik nie rośnie bez końca.
        if buf.line_count() > 2000 {
            let mut start = buf.start_iter();
            if let Some(mut cut) = buf.iter_at_line(500) {
                buf.delete(&mut start, &mut cut);
            }
        }
        let mark = buf.create_mark(None, &buf.end_iter(), false);
        self.log.scroll_mark_onscreen(&mark);
        buf.delete_mark(&mark);
    }
}

impl Default for TaskView {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_cancelled_before_start_never_runs() {
        let cancel = Cancel::default();
        cancel.cancel();
        let rx = spawn(&["true".to_string()], None, &cancel);
        assert!(matches!(rx.recv_blocking(), Ok(Event::Exit(false))));
    }
}
