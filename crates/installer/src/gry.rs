//! Ukryte gry na czas instalacji: szachy (silnik Stockfish), saper i łapanie kryształów.

use crate::i18n::{tr, trf};
use crate::ui::{Ui, say};
use crate::widgets::{column, label, row};
use crate::zywy::Mood;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Move, Position, Role, Square};
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::rc::Rc;

const NAME: &str = "gry";

/// Panel gier nad instalatorem; skaluje się razem z resztą ekranu.
pub fn open(ui: &Rc<Ui>) {
    if let Some(panel) = panel_of(ui) {
        panel.child_focus(gtk::DirectionType::TabForward);
        return;
    }
    let stack = gtk::Stack::builder().vexpand(true).hhomogeneous(true).build();
    stack.add_titled(&chess(ui), Some("szachy"), tr("Szachy"));
    stack.add_titled(&mines(ui), Some("saper"), tr("Saper"));
    stack.add_titled(&catch(), Some("lapanie"), tr("Łap kryształy"));
    let switcher = gtk::StackSwitcher::builder().stack(&stack).halign(gtk::Align::Center).hexpand(true).build();
    let close = gtk::Button::builder().label(tr("Zamknij gry")).css_classes(["c-button"]).build();
    let head = row(10);
    head.append(&switcher);
    head.append(&close);
    let panel = column(12);
    panel.set_widget_name(NAME);
    panel.add_css_class("c-games");
    panel.set_size_request(600, 640);
    panel.set_halign(gtk::Align::Center);
    panel.set_valign(gtk::Align::Center);
    panel.append(&head);
    panel.append(&stack);
    let (layer, p) = (ui.layer.clone(), panel.clone());
    close.connect_clicked(move |_| layer.remove_overlay(&p));
    let keys = gtk::EventControllerKey::new();
    let c = close.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            c.emit_clicked();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    panel.add_controller(keys);
    ui.layer.add_overlay(&panel);
    say(ui, Mood::Happy, tr("Zagrajmy! A instalacja leci sobie dalej."));
    switcher.child_focus(gtk::DirectionType::TabForward);
}

fn panel_of(ui: &Ui) -> Option<gtk::Widget> {
    let mut child = ui.layer.first_child();
    while let Some(c) = child {
        if c.widget_name() == NAME {
            return Some(c);
        }
        child = c.next_sibling();
    }
    None
}

/// Ruch silnika dla pozycji `fen`; `None`, gdy Stockfisha nie ma.
fn stockfish(fen: &str, skill: u32) -> Option<String> {
    let mut child = ["stockfish", "/usr/bin/stockfish", "/usr/games/stockfish"]
        .iter()
        .find_map(|p| Command::new(p).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok())?;
    let mut input = child.stdin.take()?;
    let output = BufReader::new(child.stdout.take()?);
    writeln!(input, "setoption name Skill Level value {skill}\nposition fen {fen}\ngo movetime 400").ok()?;
    let best = output.lines().map_while(Result::ok).find_map(|l| l.strip_prefix("bestmove ").map(|r| r.split_whitespace().next().unwrap_or("").to_string()));
    let _ = writeln!(input, "quit");
    let _ = child.wait();
    best
}

/// Zapasowy przeciwnik: mat, potem najcenniejsze bicie, inaczej cokolwiek.
fn simple_move(pos: &Chess) -> Option<Move> {
    let value = |r: Role| match r {
        Role::Pawn => 1,
        Role::Knight | Role::Bishop => 3,
        Role::Rook => 5,
        Role::Queen => 9,
        Role::King => 0,
    };
    let moves = pos.legal_moves();
    let salt = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.subsec_nanos() as usize);
    moves.iter().enumerate().max_by_key(|(i, m)| {
        let mate = pos.clone().play(**m).is_ok_and(|p| p.is_checkmate());
        (mate, m.capture().map_or(0, value), (i * 7919 + salt) % 997)
    }).map(|(_, m)| *m)
}

struct Board {
    pos: Chess,
    selected: Option<Square>,
    last: Vec<Square>,
    thinking: bool,
    skill: u32,
    /// Numer partii: spóźniona odpowiedź silnika ze starej nie może się liczyć.
    game: u32,
}

fn uci(m: Move) -> String {
    UciMove::from_move(m, CastlingMode::Standard).to_string()
}

fn chess(ui: &Rc<Ui>) -> gtk::Box {
    let state = Rc::new(RefCell::new(Board { pos: Chess::default(), selected: None, last: Vec::new(), thinking: false, skill: 3, game: 0 }));
    let status = label(tr("Grasz białymi."), "c-title");
    let grid = gtk::Grid::builder().halign(gtk::Align::Center).row_homogeneous(true).column_homogeneous(true).css_classes(["c-board"]).build();
    let cells: Vec<gtk::Button> = (0..64).map(|i| {
        let square = Square::new(i);
        let b = gtk::Button::builder().width_request(52).height_request(52).build();
        grid.attach(&b, (i % 8) as i32, (7 - i / 8) as i32, 1, 1);
        b.update_property(&[gtk::accessible::Property::Label(&square.to_string())]);
        b
    }).collect();

    let paint: Rc<dyn Fn()> = {
        let (state, cells) = (state.clone(), cells.clone());
        Rc::new(move || {
            let s = state.borrow();
            let targets: Vec<Square> = s.pos.legal_moves().iter().filter(|m| m.from() == s.selected && s.selected.is_some()).filter_map(|m| uci(*m)[2..4].parse().ok()).collect();
            for (i, cell) in cells.iter().enumerate() {
                let sq = Square::new(i as u32);
                let piece = s.pos.board().piece_at(sq);
                cell.set_label(piece.map_or("", |p| match p.role {
                    Role::King => "♚\u{fe0e}",
                    Role::Queen => "♛\u{fe0e}",
                    Role::Rook => "♜\u{fe0e}",
                    Role::Bishop => "♝\u{fe0e}",
                    Role::Knight => "♞\u{fe0e}",
                    Role::Pawn => "♟\u{fe0e}",
                }));
                let mut classes = vec![if (i / 8 + i % 8) % 2 == 0 { "dark" } else { "light" }];
                if let Some(p) = piece {
                    classes.push(if p.color == Color::White { "white" } else { "black" });
                }
                if s.selected == Some(sq) || s.last.contains(&sq) {
                    classes.push("mark");
                }
                if targets.contains(&sq) {
                    classes.push("target");
                }
                cell.set_css_classes(&classes);
            }
        })
    };

    let verdict = {
        let (state, status, ui) = (state.clone(), status.clone(), ui.clone());
        Rc::new(move || {
            let s = state.borrow();
            let text = if s.pos.is_checkmate() {
                if s.pos.turn() == Color::White {
                    say(&ui, Mood::Happy, tr("Mat! Tym razem ja."));
                    tr("Mat. Wygrywa Aksel.")
                } else {
                    say(&ui, Mood::Error, tr("Mat! Jak to zrobiłeś?!"));
                    tr("Mat. Wygrywasz!")
                }
            } else if s.pos.is_game_over() {
                tr("Remis.")
            } else if s.thinking {
                tr("Aksel myśli…")
            } else if s.pos.is_check() {
                tr("Szach!")
            } else {
                tr("Twój ruch.")
            };
            status.set_label(text);
        })
    };

    for (i, cell) in cells.iter().enumerate() {
        let (state, paint, verdict, ui) = (state.clone(), paint.clone(), verdict.clone(), ui.clone());
        cell.connect_clicked(move |_| {
            let sq = Square::new(i as u32);
            let reply = {
                let mut s = state.borrow_mut();
                if s.thinking || s.pos.turn() != Color::White {
                    return;
                }
                // Promocja zawsze na hetmana.
                let chosen = s.selected.and_then(|from| {
                    s.pos.legal_moves().iter().copied().find(|m| m.from() == Some(from) && uci(*m)[2..4] == sq.to_string() && m.promotion().is_none_or(|r| r == Role::Queen))
                });
                let Some(m) = chosen else {
                    s.selected = s.pos.board().piece_at(sq).filter(|p| p.color == Color::White).map(|_| sq);
                    drop(s);
                    paint();
                    return;
                };
                let from = s.selected.take();
                s.pos.clone().play(m).ok().map(|next| {
                    s.pos = next;
                    s.last = from.into_iter().chain([sq]).collect();
                    s.thinking = !s.pos.is_game_over();
                    (s.game, Fen::from_position(&s.pos, EnPassantMode::Legal).to_string(), s.skill, s.thinking)
                })
            };
            paint();
            verdict();
            let Some((game, fen, skill, true)) = reply else { return };
            say(&ui, Mood::Think, tr("Hmm…"));
            let (state, paint, verdict) = (state.clone(), paint.clone(), verdict.clone());
            glib::spawn_future_local(async move {
                let engine = gio::spawn_blocking(move || stockfish(&fen, skill)).await.ok().flatten();
                {
                    let mut s = state.borrow_mut();
                    if s.game != game {
                        return;
                    }
                    let m = engine.and_then(|t| UciMove::from_ascii(t.as_bytes()).ok()).and_then(|u| u.to_move(&s.pos).ok()).or_else(|| simple_move(&s.pos));
                    s.thinking = false;
                    if let Some(m) = m {
                        let text = uci(m);
                        if let Ok(next) = s.pos.clone().play(m) {
                            s.pos = next;
                            s.last = [&text[0..2], &text[2..4]].iter().filter_map(|t| t.parse().ok()).collect();
                        }
                    }
                }
                paint();
                verdict();
            });
        });
    }

    let (s, p, v) = (state.clone(), paint.clone(), verdict.clone());
    let again = gtk::Button::builder().label(tr("Od nowa")).css_classes(["c-button"]).build();
    again.connect_clicked(move |_| {
        {
            let mut b = s.borrow_mut();
            b.pos = Chess::default();
            b.selected = None;
            b.last.clear();
            b.thinking = false;
            b.game += 1;
        }
        p();
        v();
    });
    let s = state.clone();
    let level = crate::widgets::dropdown(&[tr("Łatwy"), tr("Średni"), tr("Trudny")], 1, move |i| s.borrow_mut().skill = [0, 3, 12][i]);
    let tools = row(10);
    tools.set_halign(gtk::Align::Center);
    tools.append(&level);
    tools.append(&again);
    let page = column(10);
    status.set_halign(gtk::Align::Center);
    page.append(&status);
    page.append(&grid);
    page.append(&tools);
    paint();
    page
}

const SIDE: usize = 9;
const MINES: usize = 10;

#[derive(Default)]
struct Field {
    mines: Vec<bool>,
    open: Vec<bool>,
    flag: Vec<bool>,
    over: bool,
}

fn around(i: usize) -> impl Iterator<Item = usize> {
    let (r, c) = ((i / SIDE) as isize, (i % SIDE) as isize);
    (-1..=1).flat_map(move |y| (-1..=1).map(move |x| (r + y, c + x)))
        .filter(move |&(y, x)| (y, x) != (r, c) && (0..SIDE as isize).contains(&y) && (0..SIDE as isize).contains(&x))
        .map(|(y, x)| y as usize * SIDE + x as usize)
}

impl Field {
    /// Miny losowane dopiero po pierwszym kliknięciu, więc ono nigdy nie wybucha.
    fn plant(&mut self, safe: usize, mut seed: u64) {
        self.mines = vec![false; SIDE * SIDE];
        let mut left = MINES;
        while left > 0 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let i = (seed >> 33) as usize % (SIDE * SIDE);
            if i != safe && !self.mines[i] && !around(safe).any(|n| n == i) {
                self.mines[i] = true;
                left -= 1;
            }
        }
    }

    fn reveal(&mut self, i: usize) {
        let mut queue = vec![i];
        while let Some(i) = queue.pop() {
            if self.open[i] || self.flag[i] {
                continue;
            }
            self.open[i] = true;
            if !self.mines[i] && !around(i).any(|n| self.mines[n]) {
                queue.extend(around(i));
            }
        }
    }

    fn won(&self) -> bool {
        self.open.iter().filter(|o| **o).count() == SIDE * SIDE - MINES
    }
}

fn mines(ui: &Rc<Ui>) -> gtk::Box {
    let fresh = || Field { mines: Vec::new(), open: vec![false; SIDE * SIDE], flag: vec![false; SIDE * SIDE], over: false };
    let state = Rc::new(RefCell::new(fresh()));
    let status = label(tr("Prawy przycisk stawia flagę."), "c-title");
    status.set_halign(gtk::Align::Center);
    let grid = gtk::Grid::builder().halign(gtk::Align::Center).row_spacing(3).column_spacing(3).css_classes(["c-mines"]).build();
    let cells: Vec<gtk::Button> = (0..SIDE * SIDE).map(|i| {
        let b = gtk::Button::builder().width_request(42).height_request(42).build();
        grid.attach(&b, (i % SIDE) as i32, (i / SIDE) as i32, 1, 1);
        b
    }).collect();
    let paint: Rc<dyn Fn()> = {
        let (state, cells) = (state.clone(), cells.clone());
        Rc::new(move || {
            let f = state.borrow();
            for (i, cell) in cells.iter().enumerate() {
                let near = if f.mines.is_empty() { 0 } else { around(i).filter(|&n| f.mines[n]).count() };
                let (text, class) = if f.open[i] && f.mines[i] {
                    ("✱".to_string(), "boom")
                } else if f.open[i] {
                    (if near > 0 { near.to_string() } else { String::new() }, "open")
                } else {
                    (if f.flag[i] { "⚑\u{fe0e}".to_string() } else { String::new() }, "closed")
                };
                cell.set_label(&text);
                cell.set_css_classes(&[class]);
                cell.update_property(&[gtk::accessible::Property::Label(&trf("pole {row}, {col}", &[("row", &(i / SIDE + 1).to_string()), ("col", &(i % SIDE + 1).to_string())]))]);
            }
        })
    };
    for (i, cell) in cells.iter().enumerate() {
        let (state, p, status, ui) = (state.clone(), paint.clone(), status.clone(), ui.clone());
        cell.connect_clicked(move |_| {
            {
                let mut f = state.borrow_mut();
                if f.over || f.flag[i] {
                    return;
                }
                if f.mines.is_empty() {
                    let seed = std::time::UNIX_EPOCH.elapsed().map_or(7, |d| d.as_nanos() as u64);
                    f.plant(i, seed);
                }
                f.reveal(i);
                if f.mines[i] {
                    f.over = true;
                    for n in 0..SIDE * SIDE {
                        f.open[n] |= f.mines[n];
                    }
                    status.set_label(tr("Bum! Jeszcze raz?"));
                    say(&ui, Mood::Error, tr("Bum! Spróbuj jeszcze raz."));
                } else if f.won() {
                    f.over = true;
                    status.set_label(tr("Wszystkie miny ominięte!"));
                    say(&ui, Mood::Happy, tr("Saper z Ciebie!"));
                }
            }
            p();
        });
    }
    // Flagi prawym przyciskiem.
    for (i, cell) in cells.iter().enumerate() {
        let flag = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).build();
        let (state, p) = (state.clone(), paint.clone());
        flag.connect_pressed(move |_, _, _, _| {
            {
                let mut f = state.borrow_mut();
                if !f.over && !f.open[i] {
                    f.flag[i] = !f.flag[i];
                }
            }
            p();
        });
        cell.add_controller(flag);
    }
    let again = gtk::Button::builder().label(tr("Od nowa")).css_classes(["c-button"]).halign(gtk::Align::Center).build();
    let (s, p, st) = (state.clone(), paint.clone(), status.clone());
    again.connect_clicked(move |_| {
        *s.borrow_mut() = fresh();
        st.set_label(tr("Prawy przycisk stawia flagę."));
        p();
    });
    let page = column(10);
    page.append(&status);
    page.append(&grid);
    page.append(&again);
    paint();
    page
}

struct Item {
    x: f64,
    y: f64,
    speed: f64,
    bad: bool,
}

#[derive(Default)]
struct Catch {
    x: f64,
    goal: f64,
    items: Vec<Item>,
    score: u32,
    best: u32,
    lives: u32,
    wait: f64,
    seed: u64,
    last: i64,
}

impl Catch {
    fn random(&mut self) -> f64 {
        self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (self.seed >> 40) as f64 / (1u64 << 24) as f64
    }

    fn step(&mut self, dt: f64, w: f64, h: f64) {
        // Zanim obszar dostanie rozmiar, ma szerokość 0.
        if self.lives == 0 || w < 80.0 || h < 80.0 {
            return;
        }
        self.goal = self.goal.clamp(36.0, w - 36.0);
        self.x += (self.goal - self.x) * (1.0 - (-dt * 14.0).exp());
        self.wait -= dt;
        if self.wait <= 0.0 {
            self.wait = (0.7 - f64::from(self.score) * 0.01).max(0.28);
            let (x, speed, bad) = (25.0 + self.random() * (w - 50.0), 130.0 + self.random() * 90.0 + f64::from(self.score) * 3.0, self.random() < 0.22);
            self.items.push(Item { x, y: -20.0, speed, bad });
        }
        let (x, mut score, mut lives) = (self.x, self.score, self.lives);
        self.items.retain_mut(|i| {
            i.y += i.speed * dt;
            if (h - 62.0..h - 14.0).contains(&i.y) && (i.x - x).abs() < 40.0 {
                if i.bad { lives = lives.saturating_sub(1) } else { score += 1 }
                return false;
            }
            i.y < h + 20.0
        });
        (self.score, self.lives, self.best) = (score, lives, self.best.max(score));
    }

    fn restart(&mut self) {
        (self.score, self.lives, self.wait) = (0, 3, 0.0);
        self.items.clear();
    }
}

fn catch() -> gtk::Box {
    let state = Rc::new(RefCell::new(Catch { x: 260.0, goal: 260.0, lives: 3, seed: 0x5eed, ..Catch::default() }));
    let area = gtk::DrawingArea::builder().content_width(520).content_height(440).halign(gtk::Align::Center).focusable(true).css_classes(["c-catch"]).build();
    let focused = Rc::new(Cell::new(false));
    let s = state.clone();
    area.set_draw_func(move |_, cr, w, h| {
        let (w, h) = (f64::from(w), f64::from(h));
        let s = s.borrow();
        cr.set_source_rgb(0.16, 0.10, 0.38);
        cr.rectangle(0.0, 0.0, w, h);
        let _ = cr.fill();
        for i in &s.items {
            if i.bad {
                cr.set_source_rgb(0.6, 0.62, 0.68);
                cr.rectangle(i.x - 9.0, i.y - 12.0, 18.0, 24.0);
                let _ = cr.fill();
            } else {
                cr.set_source_rgb(0.95, 0.34, 0.81);
                cr.move_to(i.x, i.y - 16.0);
                cr.line_to(i.x + 11.0, i.y - 3.0);
                cr.line_to(i.x, i.y + 16.0);
                cr.line_to(i.x - 11.0, i.y - 3.0);
                cr.close_path();
                let _ = cr.fill();
            }
        }
        // Głowa Aksela jako łapacz.
        let (x, y) = (s.x, h - 38.0);
        cr.set_source_rgb(0.56, 0.25, 0.77);
        cr.set_line_width(7.0);
        for side in [-1.0, 1.0] {
            for dy in [-16.0, 0.0, 16.0] {
                cr.move_to(x + side * 26.0, y + dy * 0.5);
                cr.line_to(x + side * 52.0, y + dy);
                let _ = cr.stroke();
            }
        }
        cr.set_source_rgb(1.0, 0.66, 0.85);
        cr.save().ok();
        cr.translate(x, y);
        cr.scale(38.0, 29.0);
        cr.arc(0.0, 0.0, 1.0, 0.0, std::f64::consts::TAU);
        cr.restore().ok();
        let _ = cr.fill();
        cr.set_source_rgb(0.18, 0.14, 0.41);
        for side in [-14.0, 14.0] {
            cr.arc(x + side, y - 4.0, 4.5, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        }
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.set_font_size(16.0);
        cr.move_to(12.0, 24.0);
        let _ = cr.show_text(&trf("Kryształy: {score}   Rekord: {best}   Życia: {lives}", &[("score", &s.score.to_string()), ("best", &s.best.to_string()), ("lives", &s.lives.to_string())]));
        if s.lives == 0 {
            cr.set_font_size(22.0);
            cr.move_to(w / 2.0 - 190.0, h / 2.0);
            let _ = cr.show_text(tr("Koniec! Kliknij, żeby zagrać jeszcze raz."));
        }
    });
    let motion = gtk::EventControllerMotion::new();
    let s = state.clone();
    motion.connect_motion(move |_, x, _| s.borrow_mut().goal = x);
    area.add_controller(motion);
    let click = gtk::GestureClick::new();
    let (s, a, f) = (state.clone(), area.clone(), focused.clone());
    click.connect_pressed(move |_, _, _, _| {
        a.grab_focus();
        f.set(true);
        if s.borrow().lives == 0 {
            s.borrow_mut().restart();
        }
    });
    area.add_controller(click);
    let keys = gtk::EventControllerKey::new();
    let s = state.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        match key {
            gdk::Key::Left => s.borrow_mut().goal -= 48.0,
            gdk::Key::Right => s.borrow_mut().goal += 48.0,
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    area.add_controller(keys);
    let s = state.clone();
    area.add_tick_callback(move |area, clock| {
        let mut s = s.borrow_mut();
        let now = clock.frame_time();
        let dt = ((now - std::mem::replace(&mut s.last, now)) as f64 / 1e6).clamp(0.0, 0.05);
        s.step(dt, f64::from(area.width()), f64::from(area.height()));
        area.queue_draw();
        glib::ControlFlow::Continue
    });
    let page = column(8);
    let hint = label(tr("Ruszaj myszką albo strzałkami. Kryształy łap, puszki omijaj."), "c-title");
    hint.set_halign(gtk::Align::Center);
    page.append(&hint);
    page.append(&area);
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_click_is_safe_and_opens_an_area() {
        for seed in 0..50 {
            let mut f = Field { open: vec![false; 81], flag: vec![false; 81], ..Field::default() };
            f.plant(40, seed);
            f.reveal(40);
            assert_eq!(f.mines.iter().filter(|m| **m).count(), MINES);
            assert!(f.open.iter().filter(|o| **o).count() >= 9 && !f.mines[40]);
        }
    }

    #[test]
    fn catch_waits_for_its_size() {
        let mut c = Catch { lives: 3, ..Catch::default() };
        c.step(0.02, 0.0, 0.0);
        assert!(c.items.is_empty());
        c.step(0.02, 520.0, 440.0);
        assert_eq!(c.items.len(), 1);
    }

    #[test]
    fn fallback_opponent_takes_the_mate() {
        let fen: Fen = "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 0 2".parse().unwrap();
        let pos: Chess = fen.into_position(CastlingMode::Standard).unwrap();
        assert_eq!(uci(simple_move(&pos).unwrap()), "d8h4");
    }
}
