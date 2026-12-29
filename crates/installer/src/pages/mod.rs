//! Zawartość dziewięciu ekranów, po jednym module na ekran.

mod account;
mod apps;
mod disk;
mod extras;
mod files;
mod install;
mod network;
mod region;
mod summary;

pub use files::{Files, apply_files, back_to_files, show_files};
pub use install::install;
pub use region::{LAYOUTS, LOCALES};
pub use summary::fill_summary;

use crate::i18n::{message, size, tr, trf};
use crate::rysunki;
use crate::system;
use crate::theme::Theme;
use crate::ui::{Ui, refresh_size, say, set_error, show};
use crate::widgets::*;
use crate::zywy::Mood;
use account::{account, peek};
use adw::prelude::*;
use apps::apps;
use crystalos_core::config::{Disk, HomePartition};
use crystalos_core::size::estimate;
use crystalos_ui::{Cancel, Event, spawn};
use disk::disk;
use extras::{extras, toggle};
use gtk::{gdk, glib};
use network::network;
use region::region;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use summary::summary;

pub fn all(ui: &Rc<Ui>) -> [gtk::Widget; 9] {
    [
        scrolled(&region(ui)),
        scrolled(&network(ui)),
        scrolled(&account(ui)),
        scrolled(&crate::desktop::page(ui)),
        scrolled(&extras(ui)),
        scrolled(&disk(ui)),
        scrolled(&apps(ui)),
        scrolled(&summary(ui)),
        column(0).upcast(),
    ]
}

fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::Widget {
    child.add_css_class("c-page");
    child.set_valign(gtk::Align::Fill);
    child.set_vexpand(true);
    gtk::ScrolledWindow::builder().child(child).overlay_scrolling(false).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).hexpand(true).build().upcast()
}
