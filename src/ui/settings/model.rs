// Copyright (C) 2026 Christos A. Daggas
// SPDX-License-Identifier: MIT

use crate::i18n::gettext;
use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk4 as gtk;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::application::tokio_runtime;
use crate::config::AppConfig;
use crate::transcription::{download_model, parakeet, qwen, ModelCatalog};

mod imp {
    use super::*;

    #[derive(Default)]
    pub(crate) struct ModelPage {
        pub(crate) engine_combo: RefCell<Option<adw::ComboRow>>,
        pub(crate) progress_bar: RefCell<Option<gtk::ProgressBar>>,
        pub(crate) download_status: RefCell<Option<gtk::Label>>,
        /// Cancel flag for the currently active model download, if any.
        pub(crate) current_cancel: RefCell<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>>,
        pub(crate) cancel_btn: RefCell<Option<gtk::Button>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ModelPage {
        const NAME: &'static str = "SttModelPage";
        type Type = super::ModelPage;
        type ParentType = adw::PreferencesPage;
    }

    impl ObjectImpl for ModelPage {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_ui();
        }
    }

    impl WidgetImpl for ModelPage {}
    impl adw::subclass::prelude::PreferencesPageImpl for ModelPage {}
}

glib::wrapper! {
    pub(crate) struct ModelPage(ObjectSubclass<imp::ModelPage>)
        @extends gtk::Widget, adw::PreferencesPage;
}

impl ModelPage {
    pub(crate) fn new() -> Self {
        glib::Object::builder()
            .property("title", "Model")
            .property("icon-name", "system-software-install-symbolic")
            .build()
    }

    pub(crate) fn set_engine(&self, backend: &str) {
        if let Some(combo) = self.imp().engine_combo.borrow().as_ref() {
            combo.set_selected(Self::backend_to_index(backend));
        }
    }

    pub(crate) fn connect_engine_changed<F: Fn(String) + 'static>(&self, callback: F) {
        if let Some(combo) = self.imp().engine_combo.borrow().as_ref() {
            combo.connect_selected_notify(move |c| {
                callback(Self::index_to_backend(c.selected()).to_string());
            });
        }
    }

    fn backend_to_index(backend: &str) -> u32 {
        match backend {
            "parakeet" => 1,
            "qwen" => 2,
            _ => 0,
        }
    }

    fn index_to_backend(index: u32) -> &'static str {
        match index {
            1 => "parakeet",
            2 => "qwen",
            _ => "whisper",
        }
    }

    fn setup_ui(&self) {
        let imp = self.imp();
        let catalog = ModelCatalog::new();

        // Engine selector — choose which transcription engine is active. Persisted
        // to config.backend, so it applies everywhere including the mini panel.
        let engine_group = adw::PreferencesGroup::new();
        engine_group.set_title(gettext("Engine").as_str());
        engine_group.set_description(Some(
            gettext(
                "Which transcription engine to use. Applies everywhere, including the mini panel.",
            )
            .as_str(),
        ));
        let engine_list = gtk::StringList::new(&["Whisper", "Parakeet v3", "Qwen3-ASR"]);
        let engine_combo = adw::ComboRow::builder()
            .title(gettext("Default Engine").as_str())
            .subtitle(gettext("Whisper, Parakeet and Qwen3-ASR all run locally.").as_str())
            .model(&engine_list)
            .build();
        engine_combo.set_selected(Self::backend_to_index(&AppConfig::load().backend));
        engine_group.add(&engine_combo);
        self.add(&engine_group);
        *imp.engine_combo.borrow_mut() = Some(engine_combo);

        let full_group = adw::PreferencesGroup::new();
        full_group.set_title(gettext("Whisper Full Models").as_str());
        full_group.set_description(Some(
            gettext("Original precision (f16). Largest size, maximum accuracy.").as_str(),
        ));

        // Quantized models group
        let quantized_group = adw::PreferencesGroup::new();
        quantized_group.set_title(gettext("Whisper Quantized Models").as_str());
        quantized_group.set_description(Some(
            gettext("5-bit quantized (Q5). Much smaller with near-identical accuracy.").as_str(),
        ));

        for model_info in catalog.models() {
            let row = self.build_download_row(Item::Whisper(model_info.clone()));
            if model_info.quantized {
                quantized_group.add(&row);
            } else {
                full_group.add(&row);
            }
        }

        self.add(&full_group);
        self.add(&quantized_group);

        let progress_group = adw::PreferencesGroup::new();
        progress_group.set_title(gettext("Download Progress").as_str());

        let progress_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        progress_box.set_margin_top(8);
        progress_box.set_margin_bottom(8);
        progress_box.set_margin_start(12);
        progress_box.set_margin_end(12);

        let progress_bar = gtk::ProgressBar::new();
        progress_bar.set_show_text(true);
        progress_bar.set_fraction(0.0);
        progress_bar.set_text(Some(gettext("No download in progress").as_str()));
        progress_box.append(&progress_bar);

        // Starts blank; filled with progress text once a download runs. Never
        // gettext("") — that returns the .mo header metadata, not an empty
        // string, so a translated build would show the PO header here.
        let download_status = gtk::Label::new(None);
        download_status.add_css_class("caption");
        download_status.add_css_class("dim-label");
        download_status.set_xalign(0.0);
        progress_box.append(&download_status);

        // Cancel button — appears only while a download is running.
        let cancel_btn = gtk::Button::with_label("Cancel");
        cancel_btn.set_halign(gtk::Align::End);
        cancel_btn.set_margin_top(4);
        cancel_btn.add_css_class("pill");
        cancel_btn.add_css_class("destructive-action");
        cancel_btn.set_visible(false);
        {
            let page_weak_cancel = self.downgrade();
            cancel_btn.connect_clicked(move |btn| {
                btn.set_sensitive(false);
                if let Some(page) = page_weak_cancel.upgrade() {
                    if let Some(flag) = page.imp().current_cancel.borrow().as_ref() {
                        flag.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                }
            });
        }
        progress_box.append(&cancel_btn);

        let progress_row = adw::ActionRow::new();
        progress_row.set_child(Some(&progress_box));
        progress_group.add(&progress_row);

        *imp.progress_bar.borrow_mut() = Some(progress_bar);
        *imp.download_status.borrow_mut() = Some(download_status);
        *imp.cancel_btn.borrow_mut() = Some(cancel_btn);

        let storage_group = adw::PreferencesGroup::new();
        storage_group.set_title(gettext("Storage").as_str());
        storage_group.set_description(Some(
            gettext("Choose where Whisper models are stored.").as_str(),
        ));

        let models_dir = crate::config::AppConfig::models_dir();
        let storage_row = adw::ActionRow::builder()
            .title(gettext("Models Directory").as_str())
            .subtitle(&*models_dir.to_string_lossy())
            .build();

        let open_btn = gtk::Button::from_icon_name("folder-open-symbolic");
        open_btn.set_tooltip_text(Some(gettext("Open in file manager").as_str()));
        open_btn.set_valign(gtk::Align::Center);
        open_btn.add_css_class("flat");
        let dir_path = models_dir.clone();
        open_btn.connect_clicked(move |btn| {
            let file = gtk::gio::File::for_path(&dir_path);
            let launcher = gtk::FileLauncher::new(Some(&file));
            let window = btn.root().and_then(|r| r.downcast::<gtk::Window>().ok());
            launcher.launch(window.as_ref(), gtk::gio::Cancellable::NONE, |_| {});
        });
        storage_row.add_suffix(&open_btn);

        let change_btn = gtk::Button::from_icon_name("document-edit-symbolic");
        change_btn.set_tooltip_text(Some(gettext("Change models directory").as_str()));
        change_btn.set_valign(gtk::Align::Center);
        change_btn.add_css_class("flat");
        let storage_row_weak = storage_row.downgrade();
        change_btn.connect_clicked(move |btn| {
            let dialog = gtk::FileDialog::builder()
                .title(gettext("Select Models Directory").as_str())
                .build();

            let storage_row_w = storage_row_weak.clone();
            if let Some(window) = btn.root().and_then(|r| r.downcast::<gtk::Window>().ok()) {
                let window2 = window.clone();
                dialog.select_folder(Some(&window), gtk::gio::Cancellable::NONE, move |result| {
                    let Ok(folder) = result else { return };
                    let Some(path) = folder.path() else { return };
                    let path_str = path.to_string_lossy().to_string();

                    // Warn before trusting a custom location: model files there
                    // are loaded by the app, so it should be a private directory
                    // the user controls (not shared/world-writable).
                    let confirm = adw::AlertDialog::new(
                        Some(gettext("Use this folder for models?").as_str()),
                        Some(&gettext(
                            "Model files will be stored in and loaded from:\n{path}\n\nChoose a private location you control — models read from a shared or world-writable directory could be replaced by another user.",
                        ).replace("{path}", &path_str)),
                    );
                    confirm.add_response("cancel", gettext("Cancel").as_str());
                    confirm.add_response("use", gettext("Use Folder").as_str());
                    confirm.set_response_appearance("use", adw::ResponseAppearance::Suggested);
                    confirm.set_default_response(Some("cancel"));
                    confirm.set_close_response("cancel");

                    let storage_row_w = storage_row_w.clone();
                    confirm.choose(&window2, gtk::gio::Cancellable::NONE, move |resp| {
                        if resp.as_str() != "use" {
                            return;
                        }
                        AppConfig::update(|config| config.model_directory = Some(path_str.clone()));
                        if let Some(row) = storage_row_w.upgrade() {
                            row.set_subtitle(&path_str);
                        }
                    });
                });
            }
        });
        storage_row.add_suffix(&change_btn);

        let reset_btn = gtk::Button::from_icon_name("edit-undo-symbolic");
        reset_btn.set_tooltip_text(Some(gettext("Reset to default location").as_str()));
        reset_btn.set_valign(gtk::Align::Center);
        reset_btn.add_css_class("flat");
        let storage_row_weak2 = storage_row.downgrade();
        reset_btn.connect_clicked(move |_| {
            AppConfig::update(|config| config.model_directory = None);
            if let Some(row) = storage_row_weak2.upgrade() {
                let default_dir = crate::config::AppConfig::default_models_dir();
                row.set_subtitle(&default_dir.to_string_lossy());
            }
        });
        storage_row.add_suffix(&reset_btn);

        storage_group.add(&storage_row);

        let parakeet_group = adw::PreferencesGroup::new();
        parakeet_group.set_title(gettext("Parakeet v3").as_str());
        parakeet_group.set_description(Some(
            "INT8 CPU model for 25 European languages, including Greek. \
             Language is detected automatically; no translation or account required. \
             Keeps the model loaded between transcriptions; switching engines, cancelling active transcription or quitting releases it.",
        ));

        parakeet_group.add(&self.build_download_row(Item::ParakeetRuntime));
        parakeet_group.add(&self.build_download_row(Item::ParakeetModel));

        self.add(&parakeet_group);

        // ── Qwen3-ASR section (local, ungated — no token needed) ────────────
        let qwen_group = adw::PreferencesGroup::new();
        qwen_group.set_title(gettext("Qwen3-ASR").as_str());
        qwen_group.set_description(Some(
            "Local multilingual speech-to-text (30 languages incl. Greek). \
             Runs offline; no account or token required.",
        ));

        qwen_group.add(&self.build_download_row(Item::QwenRuntime));

        // One downloadable row per size (both can coexist on disk). The active
        // size is chosen from the top-bar model dropdown, like Whisper.
        for (size, approx) in [("0.6B", "~0.9 GB"), ("1.7B", "~2.4 GB")] {
            qwen_group.add(&self.build_download_row(Item::QwenModel { size, approx }));
        }

        self.add(&qwen_group);
        self.add(&progress_group);
        self.add(&storage_group);
    }

    /// Build the row for one downloadable item: a size label, a
    /// Download/Downloaded pill and a trash button shown while the item is on
    /// disk. Progress is reported on the page's shared bar.
    fn build_download_row(&self, item: Item) -> adw::ActionRow {
        let row = adw::ActionRow::builder()
            .title(item.title())
            .subtitle(item.subtitle())
            .build();
        if matches!(item, Item::Whisper(_)) {
            row.set_activatable(true);
        }

        let size_label = gtk::Label::new(Some(&item.size_label()));
        size_label.add_css_class("dim-label");
        size_label.add_css_class("caption");
        row.add_suffix(&size_label);

        let installed = item.is_installed();
        let delete_btn = gtk::Button::from_icon_name("user-trash-symbolic");
        delete_btn.set_valign(gtk::Align::Center);
        delete_btn.add_css_class("flat");
        delete_btn.add_css_class("circular");
        delete_btn.set_tooltip_text(Some(&item.delete_tooltip()));
        delete_btn.set_visible(installed);

        let action_btn = gtk::Button::new();
        action_btn.set_valign(gtk::Align::Center);
        action_btn.add_css_class("pill");
        if installed {
            show_downloaded(&action_btn);
        } else {
            action_btn.set_label(&gettext("Download"));
        }

        {
            let item = item.clone();
            let page_weak = self.downgrade();
            let delete_weak = delete_btn.downgrade();
            action_btn
                .connect_clicked(move |btn| start_download(&item, &page_weak, btn, &delete_weak));
        }

        {
            let page_weak = self.downgrade();
            let action_weak = action_btn.downgrade();
            let delete_weak = delete_btn.downgrade();
            delete_btn.connect_clicked(move |btn| {
                let dialog =
                    adw::AlertDialog::new(Some(item.delete_title()), Some(&item.delete_body()));
                dialog.add_response("cancel", "Cancel");
                dialog.add_response("delete", "Delete");
                dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
                dialog.set_default_response(Some("cancel"));
                dialog.set_close_response("cancel");

                let item = item.clone();
                let page_weak = page_weak.clone();
                let action_weak = action_weak.clone();
                let delete_weak = delete_weak.clone();
                dialog.choose(btn, gtk::gio::Cancellable::NONE, move |resp| {
                    if resp.as_str() != "delete" {
                        return;
                    }
                    if let Err(e) = item.delete() {
                        tracing::warn!("Failed to delete {}: {}", item.log_name(), e);
                        return;
                    }
                    if let Some(a) = action_weak.upgrade() {
                        a.set_label(&gettext("Download"));
                        a.set_sensitive(true);
                        a.remove_css_class("success");
                    }
                    if let Some(d) = delete_weak.upgrade() {
                        d.set_visible(false);
                    }
                    // Refresh the main window's dropdown / active model.
                    if let (Item::Whisper(info), Some(page)) = (&item, page_weak.upgrade()) {
                        if let Some(main_window) = page.main_window() {
                            main_window.handle_model_deleted(&info.id);
                        }
                    }
                });
            });
        }

        row.add_suffix(&delete_btn);
        row.add_suffix(&action_btn);
        row
    }

    fn main_window(&self) -> Option<crate::ui::MainWindow> {
        self.ancestor(gtk::Window::static_type())
            .and_then(|w| w.downcast::<crate::ui::MainWindow>().ok())
    }

    pub(crate) fn set_download_progress(&self, fraction: f64, status_text: &str) {
        let imp = self.imp();
        if let Some(bar) = imp.progress_bar.borrow().as_ref() {
            bar.set_fraction(fraction);
            bar.set_text(Some(&format!("{:.0}%", fraction * 100.0)));
        }
        if let Some(label) = imp.download_status.borrow().as_ref() {
            label.set_text(status_text);
        }
    }
}

fn show_downloaded(button: &gtk::Button) {
    button.set_label(&gettext("Downloaded"));
    button.set_sensitive(false);
    button.add_css_class("success");
}

/// Handle a click on an item's Download pill: download on the Tokio runtime,
/// mirror its progress on the page's bar, and update the row when it ends.
fn start_download(
    item: &Item,
    page_weak: &glib::WeakRef<ModelPage>,
    btn: &gtk::Button,
    delete_weak: &glib::WeakRef<gtk::Button>,
) {
    if let Some(reason) = item.blocked_reason() {
        if let Some(page) = page_weak.upgrade() {
            page.set_download_progress(0.0, reason);
        }
        return;
    }
    btn.set_sensitive(false);
    btn.set_label(&gettext("Downloading…"));

    // Cancel flag — shared with the Cancel button in the progress group.
    let cancel = Arc::new(AtomicBool::new(false));
    if item.is_cancellable() {
        if let Some(page) = page_weak.upgrade() {
            *page.imp().current_cancel.borrow_mut() = Some(cancel.clone());
            if let Some(cb) = page.imp().cancel_btn.borrow().as_ref() {
                cb.set_visible(true);
                cb.set_sensitive(true);
            }
        }
    }

    let (progress_tx, progress_rx) = async_channel::bounded::<(u64, u64)>(64);
    let (done_tx, done_rx) = async_channel::bounded::<Result<(), String>>(1);
    let download = item.download(
        cancel,
        Box::new(move |downloaded, total| {
            let _ = progress_tx.send_blocking((downloaded, total));
        }),
    );
    tokio_runtime().spawn(async move {
        let _ = done_tx.send(download.await).await;
    });

    {
        let item = item.clone();
        let page_weak = page_weak.clone();
        glib::spawn_future_local(async move {
            while let Ok((downloaded, total)) = progress_rx.recv().await {
                if let Some(page) = page_weak.upgrade() {
                    let fraction = if total > 0 {
                        downloaded as f64 / total as f64
                    } else {
                        0.0
                    };
                    page.set_download_progress(fraction, &item.progress_text(downloaded, total));
                }
            }
        });
    }

    let item = item.clone();
    let page_weak = page_weak.clone();
    let btn_weak = btn.downgrade();
    let delete_weak = delete_weak.clone();
    glib::spawn_future_local(async move {
        let Ok(result) = done_rx.recv().await else {
            return;
        };
        if item.is_cancellable() {
            // Clear the shared cancel state and hide the Cancel button.
            if let Some(page) = page_weak.upgrade() {
                *page.imp().current_cancel.borrow_mut() = None;
                if let Some(cb) = page.imp().cancel_btn.borrow().as_ref() {
                    cb.set_visible(false);
                }
            }
        }
        match result {
            Ok(()) => {
                if let Some(btn) = btn_weak.upgrade() {
                    show_downloaded(&btn);
                }
                if let Some(del) = delete_weak.upgrade() {
                    del.set_visible(true);
                }
                if let Some(page) = page_weak.upgrade() {
                    page.set_download_progress(1.0, item.complete_text());
                    if let Item::Whisper(info) = &item {
                        AppConfig::update(|config| {
                            config.selected_model = info.id.clone();
                            config.first_run = false;
                        });
                        if let Some(main_window) = page.main_window() {
                            main_window.load_model_by_id(&info.id);
                        }
                    }
                }
            }
            Err(e) => {
                let cancelled = item.is_cancellable() && e.contains("cancelled");
                if let Some(btn) = btn_weak.upgrade() {
                    btn.set_label(&if cancelled {
                        gettext("Download")
                    } else {
                        gettext("Retry")
                    });
                    btn.set_sensitive(true);
                }
                if let Some(page) = page_weak.upgrade() {
                    if cancelled {
                        page.set_download_progress(0.0, "Download cancelled");
                    } else {
                        page.set_download_progress(0.0, &format!("Error: {}", e));
                    }
                }
            }
        }
    });
}

/// Progress callback handed to a download: `(downloaded, total)` bytes.
type Progress = Box<dyn Fn(u64, u64) + Send + Sync + 'static>;
type Download = Pin<Box<dyn Future<Output = Result<(), String>> + Send>>;

/// Something this page downloads into the data directory.
#[derive(Clone)]
enum Item {
    Whisper(crate::transcription::model::ModelInfo),
    ParakeetRuntime,
    ParakeetModel,
    QwenRuntime,
    QwenModel {
        size: &'static str,
        approx: &'static str,
    },
}

impl Item {
    fn title(&self) -> String {
        match self {
            Self::Whisper(info) => info.display_name.clone(),
            Self::ParakeetRuntime | Self::QwenRuntime => gettext("Runtime"),
            Self::ParakeetModel => gettext("Model Weights"),
            Self::QwenModel { size, .. } => format!("{} — {}", gettext("Model Weights"), size),
        }
    }

    fn subtitle(&self) -> String {
        match self {
            Self::Whisper(info) => format!("{} — {}", info.size_display, info.description),
            Self::ParakeetRuntime => {
                format!("sherpa-onnx 1.13.8 — {}", gettext("Transcription engine"))
            }
            Self::ParakeetModel => format!("~670 MB — {}", gettext("Parakeet TDT 0.6B v3 INT8")),
            Self::QwenRuntime => format!("~500 MB — {}", gettext("Engine + libtorch")),
            Self::QwenModel { size, approx } => format!("{} — Qwen3-ASR-{} model", approx, size),
        }
    }

    fn size_label(&self) -> String {
        match self {
            Self::Whisper(info) => info.size_display.clone(),
            Self::ParakeetRuntime => "CPU · x86_64".into(),
            Self::ParakeetModel => "~670 MB".into(),
            Self::QwenRuntime => "~500 MB".into(),
            Self::QwenModel { approx, .. } => (*approx).into(),
        }
    }

    fn delete_tooltip(&self) -> String {
        match self {
            Self::Whisper(_) => gettext("Delete this model from disk"),
            Self::ParakeetRuntime | Self::QwenRuntime => gettext("Delete the runtime from disk"),
            Self::ParakeetModel | Self::QwenModel { .. } => {
                gettext("Delete the model weights from disk")
            }
        }
    }

    fn is_installed(&self) -> bool {
        match self {
            Self::Whisper(info) => ModelCatalog::is_downloaded(&info.id),
            Self::ParakeetRuntime => parakeet::is_runtime_installed(),
            Self::ParakeetModel => parakeet::is_model_downloaded(),
            Self::QwenRuntime => qwen::is_runtime_installed(),
            Self::QwenModel { size, .. } => qwen::is_model_downloaded_size(size),
        }
    }

    /// Why a download cannot start yet, if it can't.
    fn blocked_reason(&self) -> Option<&'static str> {
        (matches!(self, Self::ParakeetModel) && !parakeet::is_runtime_installed())
            .then_some("Please download the runtime first.")
    }

    /// Only Whisper downloads honour the shared Cancel button.
    fn is_cancellable(&self) -> bool {
        matches!(self, Self::Whisper(_))
    }

    fn download(&self, cancel: Arc<AtomicBool>, progress: Progress) -> Download {
        let item = self.clone();
        Box::pin(async move {
            let result = match &item {
                Self::Whisper(info) => download_model(info, cancel, progress).await.map(drop),
                Self::ParakeetRuntime => parakeet::download_runtime(progress).await,
                Self::ParakeetModel => parakeet::download_model(progress).await,
                Self::QwenRuntime => qwen::download_runtime(progress).await,
                Self::QwenModel { size, .. } => qwen::download_model(size, progress).await,
            };
            result.map_err(|e| e.to_string())
        })
    }

    fn progress_text(&self, downloaded: u64, total: u64) -> String {
        let mb = |bytes: u64| bytes as f64 / 1_000_000.0;
        let gb = |bytes: u64| bytes as f64 / 1_000_000_000.0;
        match self {
            Self::Whisper(_) => format!("{:.0} / {:.0} MB", mb(downloaded), mb(total)),
            Self::ParakeetRuntime | Self::QwenRuntime => {
                format!("Runtime: {:.0} / {:.0} MB", mb(downloaded), mb(total))
            }
            Self::ParakeetModel => format!("Model: {:.2} / {:.2} GB", gb(downloaded), gb(total)),
            Self::QwenModel { size, .. } => {
                format!(
                    "Model {}: {:.2} / {:.2} GB",
                    size,
                    gb(downloaded),
                    gb(total)
                )
            }
        }
    }

    fn complete_text(&self) -> &'static str {
        match self {
            Self::Whisper(_) => "Download complete!",
            Self::ParakeetRuntime | Self::QwenRuntime => "Runtime download complete!",
            Self::ParakeetModel | Self::QwenModel { .. } => "Model download complete!",
        }
    }

    fn delete_title(&self) -> &'static str {
        match self {
            Self::Whisper(_) => "Delete model?",
            Self::ParakeetRuntime | Self::QwenRuntime => "Delete runtime?",
            Self::ParakeetModel | Self::QwenModel { .. } => "Delete model weights?",
        }
    }

    fn delete_body(&self) -> String {
        match self {
            Self::Whisper(info) => format!(
                "This removes the {} model from disk. You can re-download it anytime.",
                info.display_name
            ),
            Self::ParakeetRuntime => {
                "This removes the Parakeet runtime from disk. You can re-download it anytime."
                    .into()
            }
            Self::ParakeetModel => "This removes the Parakeet model (~670 MB) from disk. You can re-download it anytime.".into(),
            Self::QwenRuntime => {
                "This removes the Qwen3-ASR runtime from disk. You can re-download it anytime."
                    .into()
            }
            Self::QwenModel { size, .. } => format!(
                "This removes the Qwen3-ASR {} model from disk. You can re-download it anytime.",
                size
            ),
        }
    }

    fn delete(&self) -> crate::error::AppResult<()> {
        match self {
            Self::Whisper(info) => ModelCatalog::delete_model(&info.id),
            Self::ParakeetRuntime => parakeet::delete_runtime(),
            Self::ParakeetModel => parakeet::delete_model(),
            Self::QwenRuntime => qwen::delete_runtime(),
            Self::QwenModel { size, .. } => qwen::delete_model(size),
        }
    }

    /// Names the item in the log when deleting it fails.
    fn log_name(&self) -> String {
        match self {
            Self::Whisper(info) => format!("model {}", info.id),
            Self::ParakeetRuntime => "Parakeet runtime".into(),
            Self::ParakeetModel => "Parakeet model".into(),
            Self::QwenRuntime => "Qwen runtime".into(),
            Self::QwenModel { size, .. } => format!("Qwen model {}", size),
        }
    }
}
