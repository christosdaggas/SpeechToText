// Copyright (C) 2026 Christos A. Daggas
// SPDX-License-Identifier: MIT

//! CPU threads, GPU acceleration, and performance tuning settings.

use crate::i18n::gettext;
use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk4 as gtk;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;

use crate::config::AppConfig;

mod imp {
    use super::*;

    #[derive(Default)]
    pub(crate) struct PerformancePage {
        pub(crate) gpu_switch: RefCell<Option<adw::SwitchRow>>,
        pub(crate) cpu_fallback_switch: RefCell<Option<adw::SwitchRow>>,
        pub(crate) threads_spin: RefCell<Option<adw::SpinRow>>,
        pub(crate) beam_spin: RefCell<Option<adw::SpinRow>>,
        pub(crate) temperature_spin: RefCell<Option<adw::SpinRow>>,
        pub(crate) gpu_info_row: RefCell<Option<adw::ActionRow>>,
        pub(crate) gpu_status_icon: RefCell<Option<gtk::Image>>,
        pub(crate) initial_prompt_entry: RefCell<Option<adw::EntryRow>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PerformancePage {
        const NAME: &'static str = "SttPerformancePage";
        type Type = super::PerformancePage;
        type ParentType = adw::PreferencesPage;
    }

    impl ObjectImpl for PerformancePage {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_ui();
        }
    }

    impl WidgetImpl for PerformancePage {}
    impl adw::subclass::prelude::PreferencesPageImpl for PerformancePage {}
}

glib::wrapper! {
    pub(crate) struct PerformancePage(ObjectSubclass<imp::PerformancePage>)
        @extends gtk::Widget, adw::PreferencesPage;
}

impl PerformancePage {
    pub(crate) fn new() -> Self {
        glib::Object::builder()
            .property("title", "Performance")
            .property("icon-name", "preferences-system-symbolic")
            .build()
    }

    fn setup_ui(&self) {
        let imp = self.imp();
        let max_threads = crate::config::logical_cpus() as f64;

        // GPU Acceleration group
        let gpu_group = adw::PreferencesGroup::new();
        gpu_group.set_title(gettext("GPU Acceleration").as_str());
        gpu_group.set_description(Some(
            "Use GPU for faster transcription when available. Requires a \
             Vulkan-capable build and driver. Restart the app after changing \
             this setting.",
        ));

        let gpu_switch = adw::SwitchRow::builder()
            .title(gettext("Use GPU").as_str())
            .subtitle(gettext("Accelerate transcription with your graphics card").as_str())
            .active(true)
            .build();
        gpu_group.add(&gpu_switch);

        let cpu_fallback = adw::SwitchRow::builder()
            .title(gettext("CPU Fallback").as_str())
            .subtitle(gettext("Automatically fall back to CPU if GPU is unavailable").as_str())
            .active(true)
            .build();
        gpu_group.add(&cpu_fallback);

        // GPU info row
        let gpu_info = adw::ActionRow::builder()
            .title(gettext("GPU Status").as_str())
            .subtitle(gettext("Detecting…").as_str())
            .build();
        let gpu_status_icon = gtk::Image::from_icon_name("video-display-symbolic");
        gpu_status_icon.set_pixel_size(16);
        gpu_info.add_suffix(&gpu_status_icon);
        gpu_group.add(&gpu_info);

        self.add(&gpu_group);

        let cleanup_group = adw::PreferencesGroup::new();
        cleanup_group.set_title(&gettext("Transcript fidelity"));
        let cleanup = adw::SwitchRow::builder()
            .title(gettext("Filter low-confidence hallucinations"))
            .subtitle(gettext(
                "Preserves high or unknown confidence text. Raw text always remains available.",
            ))
            .active(crate::config::AppConfig::load().filter_hallucinations)
            .build();
        cleanup.connect_active_notify(|row| {
            crate::config::AppConfig::update(|config| {
                config.filter_hallucinations = row.is_active()
            });
        });
        cleanup_group.add(&cleanup);
        self.add(&cleanup_group);

        // CPU group
        let cpu_group = adw::PreferencesGroup::new();
        cpu_group.set_title(gettext("CPU Settings").as_str());
        cpu_group.set_description(Some(&format!(
            "This system has {} CPU cores available",
            crate::config::logical_cpus()
        )));

        let threads_adjustment = gtk::Adjustment::new(
            4.0,         // value
            1.0,         // lower
            max_threads, // upper
            1.0,         // step_increment
            4.0,         // page_increment
            0.0,         // page_size
        );

        let threads_spin = adw::SpinRow::builder()
            .title(gettext("Worker Threads").as_str())
            .subtitle(gettext("Number of CPU threads for transcription").as_str())
            .adjustment(&threads_adjustment)
            .build();
        cpu_group.add(&threads_spin);

        self.add(&cpu_group);

        let mem_group = adw::PreferencesGroup::new();
        mem_group.set_title(gettext("Memory").as_str());

        let mem_row = adw::ActionRow::builder()
            .title(gettext("Estimated Memory Usage").as_str())
            .subtitle(gettext("Depends on the selected model size").as_str())
            .build();
        let mem_label = gtk::Label::new(Some(gettext("~200 MB").as_str()));
        mem_label.add_css_class("dim-label");
        mem_row.add_suffix(&mem_label);
        mem_group.add(&mem_row);

        let beam_adjustment = gtk::Adjustment::new(
            5.0, // value
            1.0, // lower
            8.0, // upper (whisper.cpp max decoders = 8)
            1.0, // step_increment
            1.0, // page_increment
            0.0, // page_size
        );

        let beam_spin = adw::SpinRow::builder()
            .title(gettext("Beam Size").as_str())
            .subtitle(gettext("Higher values improve accuracy but use more memory").as_str())
            .adjustment(&beam_adjustment)
            .build();
        mem_group.add(&beam_spin);

        let temp_adjustment = gtk::Adjustment::new(
            0.0,  // value (default: 0.0 = greedy)
            0.0,  // lower
            1.0,  // upper
            0.05, // step_increment
            0.1,  // page_increment
            0.0,  // page_size
        );

        let temperature_spin = adw::SpinRow::builder()
            .title(gettext("Temperature").as_str())
            .subtitle(gettext("0 = deterministic, higher values add randomness").as_str())
            .adjustment(&temp_adjustment)
            .digits(2)
            .build();
        mem_group.add(&temperature_spin);

        let prompt_group = adw::PreferencesGroup::new();
        prompt_group.set_title(gettext("Custom Vocabulary").as_str());
        prompt_group.set_description(Some(
            "Provide an initial prompt to guide Whisper. \
             Include domain-specific terms, proper nouns, or acronyms.",
        ));

        let initial_prompt_entry = adw::EntryRow::builder()
            .title(gettext("Initial Prompt").as_str())
            .build();
        prompt_group.add(&initial_prompt_entry);

        self.add(&prompt_group);

        self.add(&mem_group);

        *imp.gpu_switch.borrow_mut() = Some(gpu_switch);
        *imp.cpu_fallback_switch.borrow_mut() = Some(cpu_fallback);
        *imp.threads_spin.borrow_mut() = Some(threads_spin);
        *imp.beam_spin.borrow_mut() = Some(beam_spin);
        *imp.temperature_spin.borrow_mut() = Some(temperature_spin);
        *imp.gpu_info_row.borrow_mut() = Some(gpu_info.clone());
        *imp.gpu_status_icon.borrow_mut() = Some(gpu_status_icon.clone());
        *imp.initial_prompt_entry.borrow_mut() = Some(initial_prompt_entry);

        // Restore saved settings into the widgets, THEN wire persistence so the
        // restore itself doesn't trigger redundant saves.
        self.load_from_config();
        self.connect_persistence();

        // Detect GPU status asynchronously
        self.detect_gpu_status();
    }

    /// Initialize widget values from the persisted configuration.
    fn load_from_config(&self) {
        let config = AppConfig::load();
        let imp = self.imp();
        if let Some(s) = imp.gpu_switch.borrow().as_ref() {
            s.set_active(config.use_gpu);
        }
        if let Some(s) = imp.cpu_fallback_switch.borrow().as_ref() {
            s.set_active(config.cpu_fallback);
        }
        if let Some(s) = imp.threads_spin.borrow().as_ref() {
            // 0 means "auto" — show the effective core count in the spinner.
            s.set_value(config.effective_threads() as f64);
        }
        if let Some(s) = imp.beam_spin.borrow().as_ref() {
            s.set_value(config.beam_size as f64);
        }
        if let Some(s) = imp.temperature_spin.borrow().as_ref() {
            s.set_value(config.temperature as f64);
        }
        if let Some(e) = imp.initial_prompt_entry.borrow().as_ref() {
            if let Some(ref prompt) = config.initial_prompt {
                e.set_text(prompt);
            }
        }
    }

    /// Wire each control to persist its value to the configuration on change.
    fn connect_persistence(&self) {
        let imp = self.imp();
        if let Some(s) = imp.gpu_switch.borrow().as_ref() {
            s.connect_active_notify(|s| {
                AppConfig::update(|c| c.use_gpu = s.is_active());
            });
        }
        if let Some(s) = imp.cpu_fallback_switch.borrow().as_ref() {
            s.connect_active_notify(|s| {
                AppConfig::update(|c| c.cpu_fallback = s.is_active());
            });
        }
        if let Some(s) = imp.threads_spin.borrow().as_ref() {
            s.connect_value_notify(|s| {
                AppConfig::update(|c| c.n_threads = s.value() as u32);
            });
        }
        if let Some(s) = imp.beam_spin.borrow().as_ref() {
            s.connect_value_notify(|s| {
                AppConfig::update(|c| c.beam_size = s.value() as u32);
            });
        }
        if let Some(s) = imp.temperature_spin.borrow().as_ref() {
            s.connect_value_notify(|s| {
                AppConfig::update(|c| c.temperature = s.value() as f32);
            });
        }
        if let Some(e) = imp.initial_prompt_entry.borrow().as_ref() {
            let save = super::SaveDebouncer::new(500);
            let save_flush = save.clone();
            e.connect_changed(move |e| {
                let text = e.text().to_string();
                save.schedule(Box::new(move || {
                    AppConfig::update(|c| {
                        c.initial_prompt = if text.is_empty() { None } else { Some(text) }
                    });
                }));
            });
            e.connect_unmap(move |_| save_flush.flush());
        }
    }

    fn detect_gpu_status(&self) {
        let (sender, receiver) = async_channel::bounded::<Option<String>>(1);

        std::thread::spawn(move || {
            let result =
                crate::ui::widgets::gpu_status::detect_gpu_info().map(|(name, _driver, _vram)| {
                    crate::ui::widgets::gpu_status::shorten_gpu_name_public(&name)
                });
            let _ = sender.send_blocking(result);
        });

        let page = self.clone();
        glib::spawn_future_local(async move {
            if let Ok(result) = receiver.recv().await {
                let imp = page.imp();
                if let Some(row) = imp.gpu_info_row.borrow().as_ref() {
                    if let Some(icon) = imp.gpu_status_icon.borrow().as_ref() {
                        match result {
                            Some(name) => {
                                row.set_subtitle(&name);
                                icon.set_icon_name(Some("object-select-symbolic"));
                                icon.remove_css_class("dim-label");
                                icon.add_css_class("success");
                            }
                            None => {
                                row.set_subtitle(gettext("No GPU detected — using CPU").as_str());
                                icon.set_icon_name(Some("dialog-warning-symbolic"));
                            }
                        }
                    }
                }
            }
        });
    }

    pub(crate) fn get_gpu_enabled(&self) -> bool {
        self.imp()
            .gpu_switch
            .borrow()
            .as_ref()
            .map(|s| s.is_active())
            .unwrap_or(false)
    }

    pub(crate) fn get_cpu_fallback(&self) -> bool {
        self.imp()
            .cpu_fallback_switch
            .borrow()
            .as_ref()
            .map(|s| s.is_active())
            .unwrap_or(true)
    }

    pub(crate) fn set_whisper_settings_available(&self, available: bool) {
        let imp = self.imp();
        if let Some(s) = imp.beam_spin.borrow().as_ref() {
            s.set_sensitive(available);
        }
        if let Some(s) = imp.temperature_spin.borrow().as_ref() {
            s.set_sensitive(available);
        }
        if let Some(s) = imp.initial_prompt_entry.borrow().as_ref() {
            s.set_sensitive(available);
        }
    }
}
