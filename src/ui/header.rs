// Copyright (C) 2026 Christos A. Daggas
// SPDX-License-Identifier: MIT

use crate::i18n::gettext;
use adw::subclass::prelude::*;
use gtk4 as gtk;
use gtk4::glib;
use gtk4::pango;
use gtk4::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;

use crate::ui::widgets::ThemePopover;

mod imp {
    use super::*;

    #[derive(Default)]
    pub(crate) struct HeaderControls {
        pub(crate) model_dropdown: RefCell<Option<gtk::DropDown>>,
        // `Rc` so the `connect_model_changed` closure shares the SAME list (a
        // bare `RefCell::clone()` would snapshot an independent — and stale/empty
        // — copy, so genuine user selections would never resolve to a model id).
        pub(crate) model_ids: Rc<RefCell<Vec<String>>>,
        pub(crate) status_icon: RefCell<Option<gtk::Image>>,
        pub(crate) page_title_label: RefCell<Option<gtk::Label>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for HeaderControls {
        const NAME: &'static str = "SttHeaderControls";
        type Type = super::HeaderControls;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for HeaderControls {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_ui();
        }
    }

    impl WidgetImpl for HeaderControls {}
    impl BoxImpl for HeaderControls {}
}

glib::wrapper! {
    pub(crate) struct HeaderControls(ObjectSubclass<imp::HeaderControls>)
        @extends gtk::Widget, gtk::Box;
}

impl HeaderControls {
    pub(crate) fn new() -> Self {
        glib::Object::builder()
            .property("orientation", gtk::Orientation::Vertical)
            .build()
    }

    fn setup_ui(&self) {
        let imp = self.imp();

        let header_bar = adw::HeaderBar::new();
        header_bar.add_css_class("content-headerbar");
        header_bar.set_height_request(52);
        header_bar.set_show_start_title_buttons(false);
        // Prevent AdwHeaderBar from injecting the window title in the centre;
        // the page title is intentionally left-aligned like the mockup.
        header_bar.set_title_widget(Some(&gtk::Label::new(None)));

        let page_title = gtk::Label::new(None);
        page_title.add_css_class("header-page-title");
        page_title.set_xalign(0.0);
        page_title.set_visible(false);
        header_bar.pack_start(&page_title);

        let menu_button = gtk::MenuButton::new();
        menu_button.set_icon_name("view-more-symbolic");
        menu_button.set_tooltip_text(Some(gettext("Main menu").as_str()));
        let theme_popover = ThemePopover::new();
        menu_button.set_popover(Some(&theme_popover));
        header_bar.pack_end(&menu_button);
        let diagnostics = gtk::Button::from_icon_name("dialog-information-symbolic");
        diagnostics.set_tooltip_text(Some(&gettext("Diagnostics")));
        diagnostics.set_action_name(Some("win.diagnostics"));
        header_bar.pack_end(&diagnostics);

        let model_box = gtk::Box::new(gtk::Orientation::Horizontal, 7);
        model_box.add_css_class("header-model");
        let model_icon = gtk::Image::from_icon_name("emblem-system-symbolic");
        model_icon.set_pixel_size(15);
        model_box.append(&model_icon);

        let model_list = gtk::StringList::new(&["Tiny", "Base", "Small", "Medium", "Large"]);
        let model_dropdown = gtk::DropDown::new(Some(model_list), gtk::Expression::NONE);
        model_dropdown.add_css_class("header-model-dropdown");
        model_dropdown.set_tooltip_text(Some(gettext("Select model").as_str()));
        Self::configure_fixed_width_dropdown(&model_dropdown, 150, 18);
        model_box.append(&model_dropdown);

        let status_icon = gtk::Image::from_icon_name("media-record-symbolic");
        status_icon.set_pixel_size(11);
        status_icon.add_css_class("status-dot");
        status_icon.add_css_class("error");
        model_box.append(&status_icon);
        header_bar.pack_end(&model_box);

        self.append(&header_bar);

        *imp.model_dropdown.borrow_mut() = Some(model_dropdown);
        *imp.status_icon.borrow_mut() = Some(status_icon);
        *imp.page_title_label.borrow_mut() = Some(page_title);
    }

    pub(crate) fn set_page_title(&self, title: &str) {
        if let Some(label) = self.imp().page_title_label.borrow().as_ref() {
            label.set_text(title);
            label.set_visible(!title.is_empty());
        }
    }

    fn configure_fixed_width_dropdown(dropdown: &gtk::DropDown, width: i32, max_chars: i32) {
        dropdown.set_width_request(width);
        dropdown.set_hexpand(false);
        dropdown.set_halign(gtk::Align::Start);
        let button_factory = Self::fixed_width_factory(max_chars);
        let list_factory = Self::fixed_width_factory(max_chars);
        dropdown.set_factory(Some(&button_factory));
        dropdown.set_list_factory(Some(&list_factory));
    }

    /// Create a SignalListItemFactory that renders items as fixed-width ellipsized labels.
    /// This prevents the DropDown from growing its natural size based on content.
    fn fixed_width_factory(max_chars: i32) -> gtk::SignalListItemFactory {
        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(move |_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let label = gtk::Label::new(None);
            label.set_xalign(0.0);
            label.set_ellipsize(pango::EllipsizeMode::End);
            label.set_width_chars(max_chars);
            label.set_max_width_chars(max_chars);
            item.set_child(Some(&label));
        });
        factory.connect_bind(|_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let Some(string_object) = item.item().and_downcast::<gtk::StringObject>() else {
                return;
            };
            let Some(label) = item.child().and_downcast::<gtk::Label>() else {
                return;
            };
            label.set_text(&string_object.string());
        });
        factory
    }

    pub(crate) fn set_model_status(&self, loaded: bool) {
        if let Some(icon) = self.imp().status_icon.borrow().as_ref() {
            // Use semantic CSS classes instead of hardcoded colors.
            icon.remove_css_class("error");
            icon.remove_css_class("success");
            if loaded {
                icon.add_css_class("success");
            } else {
                icon.add_css_class("error");
            }
        }
    }

    /// Select a model by index in the dropdown.
    pub(crate) fn set_selected_model(&self, index: u32) {
        if let Some(dropdown) = self.imp().model_dropdown.borrow().as_ref() {
            dropdown.set_selected(index);
        }
    }

    /// Select the dropdown entry whose id matches `id` (falls back to the first
    /// entry if not present).
    pub(crate) fn set_selected_model_by_id(&self, id: &str) {
        let imp = self.imp();
        let idx = imp
            .model_ids
            .borrow()
            .iter()
            .position(|m| m == id)
            .unwrap_or(0) as u32;
        if let Some(dropdown) = imp.model_dropdown.borrow().as_ref() {
            dropdown.set_selected(idx);
        }
    }

    /// Update the model dropdown items based on the selected backend.
    /// For Whisper, only shows models that are actually downloaded.
    /// `downloaded` is a list of (model_id, display_name) for downloaded models.
    pub(crate) fn update_models_for_backend(&self, backend: &str, downloaded: &[(String, String)]) {
        let imp = self.imp();
        if let Some(dropdown) = imp.model_dropdown.borrow().as_ref() {
            if backend == "parakeet" {
                let model_list = gtk::StringList::new(&["Parakeet v3 (INT8 CPU)"]);
                dropdown.set_model(Some(&model_list));
                dropdown.set_selected(0);
                dropdown.set_sensitive(false);
                *imp.model_ids.borrow_mut() = vec!["parakeet-tdt-0.6b-v3".to_string()];
            } else if backend == "qwen" {
                // List only the DOWNLOADED Qwen3-ASR sizes, like the Whisper
                // dropdown. ids are the size strings ("0.6B"/"1.7B").
                let mut names: Vec<&str> = Vec::new();
                let mut ids: Vec<String> = Vec::new();
                if crate::transcription::qwen::is_model_downloaded_size("0.6B") {
                    names.push("Qwen3 0.6B");
                    ids.push("0.6B".to_string());
                }
                if crate::transcription::qwen::is_model_downloaded_size("1.7B") {
                    names.push("Qwen3 1.7B");
                    ids.push("1.7B".to_string());
                }
                if names.is_empty() {
                    let model_list = gtk::StringList::new(&["No model downloaded"]);
                    dropdown.set_model(Some(&model_list));
                    dropdown.set_selected(0);
                    dropdown.set_sensitive(false);
                    *imp.model_ids.borrow_mut() = Vec::new();
                } else {
                    let model_list = gtk::StringList::new(&names);
                    dropdown.set_model(Some(&model_list));
                    dropdown.set_selected(0);
                    dropdown.set_sensitive(true);
                    *imp.model_ids.borrow_mut() = ids;
                }
            } else if downloaded.is_empty() {
                let model_list = gtk::StringList::new(&["No models downloaded"]);
                dropdown.set_model(Some(&model_list));
                dropdown.set_selected(0);
                dropdown.set_sensitive(false);
                *imp.model_ids.borrow_mut() = Vec::new();
            } else {
                let names: Vec<&str> = downloaded.iter().map(|(_, name)| name.as_str()).collect();
                let ids: Vec<String> = downloaded.iter().map(|(id, _)| id.clone()).collect();
                let model_list = gtk::StringList::new(&names);
                dropdown.set_model(Some(&model_list));
                dropdown.set_selected(0);
                dropdown.set_sensitive(true);
                *imp.model_ids.borrow_mut() = ids;
            }
        }
    }

    /// Connect a callback for when the model dropdown selection changes.
    pub(crate) fn connect_model_changed<F: Fn(String) + 'static>(&self, callback: F) {
        let ids_ref = self.imp().model_ids.clone();
        if let Some(dropdown) = self.imp().model_dropdown.borrow().as_ref() {
            dropdown.connect_selected_notify(move |dd| {
                let index = dd.selected() as usize;
                let ids = ids_ref.borrow();
                if let Some(model_id) = ids.get(index) {
                    callback(model_id.clone());
                }
            });
        }
    }
}
