// Copyright (C) 2026 Christos A. Daggas
// SPDX-License-Identifier: MIT

use crate::i18n::gettext;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk4 as gtk;
use gtk4::glib;
use libadwaita as adw;

use crate::config::AppConfig;

mod imp {
    use super::*;

    #[derive(Default)]
    pub(crate) struct ThemePopover;

    #[glib::object_subclass]
    impl ObjectSubclass for ThemePopover {
        const NAME: &'static str = "SttThemePopover";
        type Type = super::ThemePopover;
        type ParentType = gtk::Popover;
    }

    impl ObjectImpl for ThemePopover {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            // Scoped CSS class so style.css targets only this popover,
            // not every popover in the application.
            obj.add_css_class("stt-theme-menu");
            obj.setup_ui();
        }
    }

    impl WidgetImpl for ThemePopover {}
    impl PopoverImpl for ThemePopover {}
}

glib::wrapper! {
    pub(crate) struct ThemePopover(ObjectSubclass<imp::ThemePopover>)
        @extends gtk::Widget, gtk::Popover;
}

impl ThemePopover {
    pub(crate) fn new() -> Self {
        glib::Object::builder().build()
    }

    fn setup_ui(&self) {
        let main_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(0)
            .width_request(280)
            .build();

        let theme_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(18)
            .halign(gtk::Align::Center)
            .margin_top(18)
            .margin_bottom(18)
            .build();

        // (config value, CSS class, colour scheme) — in button order.
        const THEMES: [(&str, &str, adw::ColorScheme); 3] = [
            ("system", "theme-default", adw::ColorScheme::Default),
            ("light", "theme-light", adw::ColorScheme::ForceLight),
            ("dark", "theme-dark", adw::ColorScheme::ForceDark),
        ];
        let tooltips = [gettext("System"), gettext("Light"), gettext("Dark")];

        fn create_theme_content(css_class: &str, is_selected: bool) -> gtk::Overlay {
            let overlay = gtk::Overlay::new();
            let icon = gtk::Box::builder()
                .width_request(44)
                .height_request(44)
                .build();
            icon.add_css_class("theme-selector");
            icon.add_css_class(css_class);
            overlay.set_child(Some(&icon));

            if is_selected {
                let check = gtk::Image::from_icon_name("object-select-symbolic");
                check.add_css_class("theme-check");
                check.set_halign(gtk::Align::Center);
                check.set_valign(gtk::Align::Center);
                overlay.add_overlay(&check);
            }
            overlay
        }

        let buttons: Vec<gtk::ToggleButton> = THEMES
            .iter()
            .zip(&tooltips)
            .map(|((_, css_class, _), tooltip)| {
                let btn = gtk::ToggleButton::new();
                btn.set_child(Some(&create_theme_content(css_class, false)));
                btn.set_tooltip_text(Some(tooltip));
                btn.add_css_class("flat");
                btn.add_css_class("circular");
                btn.add_css_class("theme-button");
                btn
            })
            .collect();
        for btn in &buttons[1..] {
            btn.set_group(Some(&buttons[0]));
        }

        let current = match adw::StyleManager::default().color_scheme() {
            adw::ColorScheme::ForceLight => 1,
            adw::ColorScheme::ForceDark => 2,
            _ => 0,
        };
        buttons[current].set_active(true);
        buttons[current].set_child(Some(&create_theme_content(THEMES[current].1, true)));

        // Connected after the initial selection so it is not saved back.
        let weak: Vec<_> = buttons.iter().map(|b| b.downgrade()).collect();
        for (selected, btn) in buttons.iter().enumerate() {
            let weak = weak.clone();
            btn.connect_toggled(move |btn| {
                if !btn.is_active() {
                    return;
                }
                let (theme, _, scheme) = THEMES[selected];
                adw::StyleManager::default().set_color_scheme(scheme);
                Self::save_theme(theme);
                for (i, other) in weak.iter().enumerate() {
                    if let Some(other) = other.upgrade() {
                        other.set_child(Some(&create_theme_content(THEMES[i].1, i == selected)));
                    }
                }
            });
            theme_box.append(btn);
        }
        main_box.append(&theme_box);

        let separator = gtk::Separator::new(gtk::Orientation::Horizontal);
        separator.set_margin_start(12);
        separator.set_margin_end(12);
        main_box.append(&separator);

        let menu_list = gtk::Box::new(gtk::Orientation::Vertical, 2);
        menu_list.set_margin_top(6);
        menu_list.set_margin_bottom(6);
        menu_list.set_margin_start(6);
        menu_list.set_margin_end(6);

        fn menu_item(icon_name: &str, label: &str, action: &str) -> gtk::Button {
            let content = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            content.set_margin_start(6);
            content.set_margin_end(6);
            content.set_margin_top(8);
            content.set_margin_bottom(8);
            let label = gtk::Label::new(Some(label));
            label.set_halign(gtk::Align::Start);
            label.set_hexpand(true);
            content.append(&gtk::Image::from_icon_name(icon_name));
            content.append(&label);
            let btn = gtk::Button::new();
            btn.set_child(Some(&content));
            btn.add_css_class("flat");
            btn.add_css_class("menu-item");
            btn.set_action_name(Some(action));
            btn
        }

        menu_list.append(&menu_item(
            "edit-copy-symbolic",
            &gettext("Copy last dictation"),
            "app.copy-last-dictation",
        ));
        menu_list.append(&menu_item(
            "dialog-information-symbolic",
            &gettext("What's New"),
            "app.whats-new",
        ));
        menu_list.append(&menu_item(
            "help-about-symbolic",
            &gettext("About Speech to Text"),
            "app.about",
        ));
        menu_list.append(&menu_item(
            "application-exit-symbolic",
            &gettext("Quit"),
            "app.quit",
        ));

        main_box.append(&menu_list);
        self.set_child(Some(&main_box));
    }

    fn save_theme(theme: &str) {
        AppConfig::update(|config| config.theme = Some(theme.to_string()));
    }

    pub(crate) fn apply_theme(theme: &str) {
        let style_manager = adw::StyleManager::default();
        match theme {
            "light" => style_manager.set_color_scheme(adw::ColorScheme::ForceLight),
            "dark" => style_manager.set_color_scheme(adw::ColorScheme::ForceDark),
            _ => style_manager.set_color_scheme(adw::ColorScheme::Default),
        }
    }
}

impl Default for ThemePopover {
    fn default() -> Self {
        Self::new()
    }
}
