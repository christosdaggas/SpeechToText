// Copyright (C) 2026 Christos A. Daggas
// SPDX-License-Identifier: MIT

//! Pieces shared by the two result surfaces: the transcript view in the main
//! window and the mini panel's result page.

use crate::i18n::gettext;
use gtk4 as gtk;
use gtk4::prelude::*;

/// "128 words · 96 wpm" (or just "128 words" without a rate). Callers choose
/// what to show for zero words.
pub(crate) fn stats_text(words: usize, wpm: Option<u32>) -> String {
    let word_label = if words == 1 {
        gettext("word")
    } else {
        gettext("words")
    };
    let base = format!("{} {}", words, word_label);
    match wpm {
        Some(v) => format!("{} · {} wpm", base, v),
        None => base,
    }
}

/// Replace the items of an Actions popover `list` with one menu item per preset
/// name. Clicking item `i` closes `popover` and calls `on_activate(i)`. Returns
/// the new items so the caller can toggle their sensitivity.
pub(crate) fn fill_actions_menu(
    list: &gtk::Box,
    popover: Option<&gtk::Popover>,
    names: &[String],
    on_activate: impl Fn(usize) + Clone + 'static,
) -> Vec<gtk::Button> {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    let mut buttons = Vec::with_capacity(names.len());
    for (i, name) in names.iter().enumerate() {
        let btn = gtk::Button::with_label(name);
        btn.add_css_class("flat");
        btn.add_css_class("menu-item");
        btn.set_halign(gtk::Align::Fill);
        if let Some(label) = btn.child().and_downcast::<gtk::Label>() {
            label.set_xalign(0.0);
        }
        let pop_weak = popover.map(|p| p.downgrade());
        let on_activate = on_activate.clone();
        btn.connect_clicked(move |_| {
            if let Some(p) = pop_weak.as_ref().and_then(|p| p.upgrade()) {
                p.popdown();
            }
            on_activate(i);
        });
        list.append(&btn);
        buttons.push(btn);
    }
    buttons
}
