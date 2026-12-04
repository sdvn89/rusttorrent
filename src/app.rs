use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bytes::Bytes;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Sense, Stroke, Vec2};
use egui_extras::{Column, TableBuilder};

use crate::config::{AppSettings, Language, ThemeMode};
use crate::engine::{
    EngineCommand, EngineEvent, EngineHandle, EngineSnapshot, TorrentDetailSnapshot,
    TorrentPreview, TorrentStatusKind, TorrentSummary,
};
use crate::format::{format_bytes, format_duration, format_ratio, format_speed_mbps};
use crate::i18n::{Strings, strings};
use crate::theme::{
    self, MacPalette, destructive_button, icon_action_button, primary_button, segmented_control,
    sidebar_nav_item, status_pill, subtle_button, thin_progress_bar,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilterTab {
    All,
    Downloading,
    Seeding,
    Paused,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DetailTab {
    General,
    Files,
    Peers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortBy {
    Name,
    Progress,
    Speed,
    Size,
    Status,
}

#[derive(Debug, Clone)]
struct AddMagnetModal {
    url: String,
    folder: String,
    paused: bool,
    choose_files: bool,
    loading: bool,
    error: Option<String>,
}

#[derive(Debug, Clone)]
struct PreviewModal {
    preview: TorrentPreview,
    folder: String,
    paused: bool,
    selected: Vec<bool>,
}

#[derive(Debug, Clone)]
struct DeleteModal {
    id: usize,
    name: String,
    delete_files: bool,
}

#[derive(Debug, Clone)]
struct SettingsModal {
    download_dir: String,
    download_limit_kib: String,
    upload_limit_kib: String,
    listen_port: String,
    enable_dht: bool,
    enable_upnp: bool,
    language: Language,
    theme: ThemeMode,
}

struct Toast {
    text: String,
    is_error: bool,
    expires_at: Instant,
}

pub struct TorrentApp {
    settings: AppSettings,
    engine: EngineHandle,
    startup_args: Vec<String>,
    startup_args_processed: bool,

    filter: FilterTab,
    search: String,
    sort_by: SortBy,
    sort_asc: bool,
    selected_id: Option<usize>,
    detail_tab: DetailTab,

    file_drafts: HashMap<usize, Vec<bool>>,

    add_magnet_modal: Option<AddMagnetModal>,
    preview_modal: Option<PreviewModal>,
    delete_modal: Option<DeleteModal>,
    settings_modal: Option<SettingsModal>,
    toast: Option<Toast>,
}

impl TorrentApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        settings: AppSettings,
        startup_args: Vec<String>,
    ) -> Self {
        theme::setup_fonts(&cc.egui_ctx);
        theme::apply_mac_theme(&cc.egui_ctx, settings.theme);

        let engine = EngineHandle::start(settings.clone(), cc.egui_ctx.clone());

        Self {
            settings,
            engine,
            startup_args,
            startup_args_processed: false,
            filter: FilterTab::All,
            search: String::new(),
            sort_by: SortBy::Name,
            sort_asc: true,
            selected_id: None,
            detail_tab: DetailTab::General,
            file_drafts: HashMap::new(),
            add_magnet_modal: None,
            preview_modal: None,
            delete_modal: None,
            settings_modal: None,
            toast: None,
        }
    }

    fn strings(&self) -> &'static Strings {
        strings(self.settings.language)
    }

    fn palette(&self) -> MacPalette {
        theme::palette(self.settings.theme)
    }

    fn show_toast(&mut self, text: impl Into<String>, is_error: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            is_error,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
    }

    fn process_events(&mut self) {
        let events = self.engine.drain_events();
        for ev in events {
            match ev {
                EngineEvent::PreviewReady(preview) => {
                    self.add_magnet_modal = None;
                    let folder = preview.default_folder.to_string_lossy().into_owned();
                    let selected = preview.files.iter().map(|f| f.included).collect();
                    self.preview_modal = Some(PreviewModal {
                        preview,
                        folder,
                        paused: false,
                        selected,
                    });
                }
                EngineEvent::PreviewError(err) => {
                    if let Some(modal) = &mut self.add_magnet_modal {
                        modal.loading = false;
                        modal.error = Some(err);
                    } else {
                        self.show_toast(err, true);
                    }
                }
                EngineEvent::Info(msg) => self.show_toast(msg, false),
                EngineEvent::Error(err) => self.show_toast(err, true),
            }
        }

        if let Some(toast) = &self.toast
            && Instant::now() >= toast.expires_at
        {
            self.toast = None;
        }
    }

    fn process_startup_args(&mut self, ready: bool) {
        if self.startup_args_processed || !ready {
            return;
        }
        self.startup_args_processed = true;
        let args = std::mem::take(&mut self.startup_args);
        for arg in args {
            let trimmed = arg.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.starts_with("magnet:")
                || trimmed.starts_with("http://")
                || trimmed.starts_with("https://")
            {
                self.engine.send(EngineCommand::QuickAddUrl {
                    url: trimmed.to_owned(),
                    output_folder: self.settings.download_dir.clone(),
                    paused: false,
                });
            } else {
                self.open_torrent_file_path(Path::new(trimmed));
            }
        }
    }

    fn open_torrent_file_path(&mut self, path: &Path) {
        match std::fs::read(path) {
            Ok(data) => {
                self.engine.send(EngineCommand::PreviewBytes {
                    bytes: Bytes::from(data),
                    default_folder: self.settings.download_dir.clone(),
                });
            }
            Err(err) => {
                self.show_toast(format!("{}: {err}", path.display()), true);
            }
        }
    }

    fn open_torrent_picker(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Torrent", &["torrent"])
            .pick_file()
        {
            self.open_torrent_file_path(&path);
        }
    }

    fn open_add_magnet_modal(&mut self) {
        self.add_magnet_modal = Some(AddMagnetModal {
            url: String::new(),
            folder: self.settings.download_dir.to_string_lossy().into_owned(),
            paused: false,
            choose_files: true,
            loading: false,
            error: None,
        });
    }

    fn open_settings_modal(&mut self) {
        self.settings_modal = Some(SettingsModal {
            download_dir: self.settings.download_dir.to_string_lossy().into_owned(),
            download_limit_kib: self.settings.download_limit_kib.to_string(),
            upload_limit_kib: self.settings.upload_limit_kib.to_string(),
            listen_port: self.settings.listen_port.to_string(),
            enable_dht: self.settings.enable_dht,
            enable_upnp: self.settings.enable_upnp,
            language: self.settings.language,
            theme: self.settings.theme,
        });
    }

    fn select_torrent(&mut self, id: Option<usize>) {
        if self.selected_id != id {
            self.selected_id = id;
            self.engine.send(EngineCommand::SelectTorrent(id));
        }
    }

    fn handle_drag_and_drop(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for file in dropped {
            self.open_torrent_file_path(file.path());
        }

        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering {
            let s = self.strings();
            let p = self.palette();
            let rect = ctx.content_rect();
            egui::Area::new(egui::Id::unique("drop_overlay"))
                .order(egui::Order::Foreground)
                .fixed_pos(rect.min)
                .show(ctx, |ui| {
                    let painter = ui.painter();
                    painter.rect_filled(
                        rect,
                        0.0,
                        Color32::from_rgba_unmultiplied(12, 12, 14, 185),
                    );
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        ui.centered_and_justified(|ui| {
                            egui::Frame::new()
                                .fill(p.elevated_bg)
                                .stroke(Stroke::new(1.5, p.accent))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(Margin::symmetric(36, 28))
                                .show(ui, |ui| {
                                    ui.vertical_centered(|ui| {
                                        ui.label(
                                            RichText::new(s.drop_overlay_title)
                                                .size(19.0)
                                                .strong()
                                                .color(p.text_primary),
                                        );
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new(s.drop_overlay_subtitle)
                                                .size(13.0)
                                                .color(p.text_secondary),
                                        );
                                    });
                                });
                        });
                    });
                });
        }
    }

    fn render_top_toolbar(&mut self, ui: &mut egui::Ui, snap: &EngineSnapshot) {
        let s = self.strings();
        let p = self.palette();
        let selected_summary = self
            .selected_id
            .and_then(|id| snap.torrents.iter().find(|t| t.id == id));

        egui::Panel::top("top_toolbar")
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(p.toolbar_bg)
                    .stroke(Stroke::new(1.0, p.hairline))
                    .inner_margin(Margin::symmetric(14, 10)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if primary_button(ui, p, s.add_magnet_btn).clicked() {
                        self.open_add_magnet_modal();
                    }
                    if subtle_button(ui, p, s.add_torrent_btn).clicked() {
                        self.open_torrent_picker();
                    }

                    ui.add_space(6.0);
                    paint_vertical_hairline(ui, p.hairline, 18.0);
                    ui.add_space(6.0);

                    let has_sel = selected_summary.is_some();
                    let is_paused = selected_summary
                        .is_some_and(|t| t.status == TorrentStatusKind::Paused);

                    let toggle_label = if is_paused {
                        s.resume_btn
                    } else {
                        s.pause_btn
                    };
                    if icon_action_button(ui, p, toggle_label, has_sel).clicked()
                        && let Some(id) = self.selected_id
                    {
                        if is_paused {
                            self.engine.send(EngineCommand::Resume(id));
                        } else {
                            self.engine.send(EngineCommand::Pause(id));
                        }
                    }

                    if icon_action_button(ui, p, s.open_folder_btn, has_sel).clicked()
                        && let Some(t) = selected_summary
                    {
                        open_folder(&t.output_folder);
                    }

                    if icon_action_button(ui, p, s.remove_btn, has_sel).clicked()
                        && let Some(t) = selected_summary
                    {
                        self.delete_modal = Some(DeleteModal {
                            id: t.id,
                            name: t.name.clone(),
                            delete_files: false,
                        });
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if subtle_button(ui, p, s.settings_btn).clicked() {
                            self.open_settings_modal();
                        }

                        if icon_action_button(ui, p, self.settings.language.code(), true).clicked()
                        {
                            self.settings.language = self.settings.language.toggle();
                            let _ = self.settings.save();
                        }

                        let theme_label = match self.settings.theme {
                            ThemeMode::Dark => s.theme_dark_label,
                            ThemeMode::Light => s.theme_light_label,
                        };
                        if icon_action_button(ui, p, theme_label, true).clicked() {
                            self.settings.theme = self.settings.theme.toggle();
                            theme::apply_mac_theme(ui.ctx(), self.settings.theme);
                            let _ = self.settings.save();
                        }

                        ui.add_space(4.0);

                        egui::Frame::new()
                            .fill(p.control_bg)
                            .stroke(Stroke::new(1.0, p.hairline))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.search)
                                            .hint_text(s.search_hint)
                                            .frame(egui::Frame::NONE)
                                            .desired_width(160.0),
                                    );
                                    if !self.search.is_empty()
                                        && ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("×")
                                                        .color(p.text_secondary)
                                                        .small(),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE),
                                            )
                                            .clicked()
                                    {
                                        self.search.clear();
                                    }
                                });
                            });
                    });
                });
            });
    }

    fn render_status_bar(&mut self, ui: &mut egui::Ui, snap: &EngineSnapshot) {
        let s = self.strings();
        let p = self.palette();

        egui::Panel::bottom("status_bar")
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(p.sidebar_bg)
                    .stroke(Stroke::new(1.0, p.hairline))
                    .inner_margin(Margin::symmetric(14, 5)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "↓ {}",
                            format_speed_mbps(snap.overview.down_speed_mbps)
                        ))
                        .color(p.accent)
                        .small(),
                    );
                    ui.label(RichText::new("·").color(p.text_muted).small());
                    ui.label(
                        RichText::new(format!(
                            "↑ {}",
                            format_speed_mbps(snap.overview.up_speed_mbps)
                        ))
                        .color(p.green)
                        .small(),
                    );
                    ui.label(RichText::new("·").color(p.text_muted).small());
                    ui.label(
                        RichText::new(format!("{}: {}", s.status_peers, snap.overview.live_peers))
                            .color(p.text_secondary)
                            .small(),
                    );
                    ui.label(RichText::new("·").color(p.text_muted).small());

                    let (dht_dot, dht_text) = if snap.overview.dht_enabled {
                        (p.green, s.status_dht_on)
                    } else {
                        (p.text_muted, s.status_dht_off)
                    };
                    let (dot_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter()
                        .circle_filled(dot_rect.center(), 3.0, dht_dot);
                    ui.label(RichText::new(dht_text).color(p.text_secondary).small());

                    ui.label(RichText::new("·").color(p.text_muted).small());

                    let limit_text = if self.settings.download_limit_kib == 0
                        && self.settings.upload_limit_kib == 0
                    {
                        s.status_limits_none.to_owned()
                    } else {
                        let dl = if self.settings.download_limit_kib == 0 {
                            "∞".to_owned()
                        } else {
                            format!("{} KiB/s", self.settings.download_limit_kib)
                        };
                        let ul = if self.settings.upload_limit_kib == 0 {
                            "∞".to_owned()
                        } else {
                            format!("{} KiB/s", self.settings.upload_limit_kib)
                        };
                        format!("↓{dl}  ↑{ul}")
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(limit_text).color(p.text_secondary).small(),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        )
                        .clicked()
                    {
                        self.open_settings_modal();
                    }

                    if let Some(toast) = &self.toast {
                        ui.add_space(8.0);
                        let (fg, bg) = if toast.is_error {
                            (p.red, p.pill_red)
                        } else {
                            (p.green, p.pill_green)
                        };
                        status_pill(ui, &toast.text, fg, bg);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{}: {}",
                                s.status_uptime,
                                format_duration(snap.overview.uptime_seconds)
                            ))
                            .color(p.text_muted)
                            .small(),
                        );
                    });
                });
            });
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, snap: &EngineSnapshot) {
        let s = self.strings();
        let p = self.palette();

        let count_all = snap.torrents.len();
        let count_dl = snap
            .torrents
            .iter()
            .filter(|t| {
                matches!(
                    t.status,
                    TorrentStatusKind::Downloading | TorrentStatusKind::Initializing
                )
            })
            .count();
        let count_seed = snap
            .torrents
            .iter()
            .filter(|t| t.status == TorrentStatusKind::Seeding)
            .count();
        let count_paused = snap
            .torrents
            .iter()
            .filter(|t| t.status == TorrentStatusKind::Paused)
            .count();
        let count_err = snap
            .torrents
            .iter()
            .filter(|t| t.status == TorrentStatusKind::Error)
            .count();

        egui::Panel::left("sidebar")
            .resizable(true)
            .default_size(205.0)
            .min_size(170.0)
            .max_size(260.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(p.sidebar_bg)
                    .stroke(Stroke::new(1.0, p.hairline))
                    .inner_margin(Margin::symmetric(10, 12)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    let (dot_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 4.5, p.accent);
                    ui.label(
                        RichText::new("RustTorrent")
                            .size(15.0)
                            .strong()
                            .color(p.text_primary),
                    );
                });

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(s.filters_heading)
                            .small()
                            .strong()
                            .color(p.text_muted),
                    );
                });
                ui.add_space(4.0);

                let items = [
                    (FilterTab::All, s.filter_all, count_all, p.text_secondary),
                    (FilterTab::Downloading, s.filter_downloading, count_dl, p.accent),
                    (FilterTab::Seeding, s.filter_seeding, count_seed, p.green),
                    (FilterTab::Paused, s.filter_paused, count_paused, p.text_muted),
                    (FilterTab::Error, s.filter_error, count_err, p.red),
                ];

                for (tab, label, count, dot_color) in items {
                    if sidebar_nav_item(ui, p, dot_color, label, count, self.filter == tab)
                        .clicked()
                    {
                        self.filter = tab;
                    }
                }

                ui.add_space(16.0);
                let line_rect = ui.available_rect_before_wrap();
                ui.painter().hline(
                    line_rect.left() + 6.0..=line_rect.right() - 6.0,
                    line_rect.top(),
                    Stroke::new(1.0, p.hairline),
                );
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(s.batch_heading)
                            .small()
                            .strong()
                            .color(p.text_muted),
                    );
                });
                ui.add_space(6.0);

                if ui
                    .add_sized(
                        [ui.available_width(), 28.0],
                        egui::Button::new(RichText::new(s.resume_all_btn).color(p.text_primary))
                            .fill(p.control_bg)
                            .stroke(Stroke::new(1.0, p.hairline))
                            .corner_radius(CornerRadius::same(7)),
                    )
                    .clicked()
                {
                    self.engine.send(EngineCommand::ResumeAll);
                }
                ui.add_space(4.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 28.0],
                        egui::Button::new(RichText::new(s.pause_all_btn).color(p.text_primary))
                            .fill(p.control_bg)
                            .stroke(Stroke::new(1.0, p.hairline))
                            .corner_radius(CornerRadius::same(7)),
                    )
                    .clicked()
                {
                    self.engine.send(EngineCommand::PauseAll);
                }
            });
    }

    fn render_detail_panel(&mut self, ui: &mut egui::Ui, snap: &EngineSnapshot) {
        let Some(detail) = &snap.selected_detail else {
            return;
        };
        let detail = detail.clone();
        let s = self.strings();
        let p = self.palette();

        egui::Panel::bottom("detail_panel")
            .resizable(true)
            .default_size(240.0)
            .min_size(160.0)
            .max_size(420.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(p.toolbar_bg)
                    .stroke(Stroke::new(1.0, p.hairline))
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&detail.name)
                            .strong()
                            .size(14.0)
                            .color(p.text_primary),
                    );
                    let (st_label, st_fg, st_bg) = status_colors(detail.status, s, p);
                    status_pill(ui, st_label, st_fg, st_bg);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("×").color(p.text_secondary).size(15.0),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                            )
                            .clicked()
                        {
                            self.select_torrent(None);
                        }

                        ui.add_space(8.0);
                        segmented_control(
                            ui,
                            p,
                            &mut self.detail_tab,
                            &[
                                (DetailTab::General, s.tab_general),
                                (DetailTab::Files, s.tab_files),
                                (DetailTab::Peers, s.tab_peers),
                            ],
                        );
                    });
                });

                ui.add_space(8.0);

                match self.detail_tab {
                    DetailTab::General => self.render_detail_general(ui, &detail),
                    DetailTab::Files => self.render_detail_files(ui, &detail),
                    DetailTab::Peers => self.render_detail_peers(ui, &detail),
                }
            });
    }

    fn render_detail_general(&mut self, ui: &mut egui::Ui, detail: &TorrentDetailSnapshot) {
        let s = self.strings();
        let p = self.palette();
        let frac = if detail.total_bytes == 0 {
            0.0
        } else {
            (detail.progress_bytes as f64 / detail.total_bytes as f64).clamp(0.0, 1.0) as f32
        };
        let (_, bar_fg, _) = status_colors(detail.status, s, p);

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{:.1}%  ·  {} / {}",
                        frac * 100.0,
                        format_bytes(detail.progress_bytes),
                        format_bytes(detail.total_bytes)
                    ))
                    .small()
                    .color(p.text_secondary),
                );
            });
            ui.add_space(3.0);
            thin_progress_bar(ui, frac, bar_fg, p.track_bg, 6.0);
            ui.add_space(10.0);

            egui::Grid::new("detail_general_grid")
                .num_columns(2)
                .spacing([20.0, 6.0])
                .show(ui, |ui| {
                    ui.label(RichText::new(s.detail_info_hash).small().color(p.text_secondary));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&detail.info_hash).monospace().small());
                        if subtle_button(ui, p, s.copy_btn).clicked() {
                            ui.ctx().copy_text(detail.info_hash.clone());
                            self.show_toast(s.copied_toast, false);
                        }
                    });
                    ui.end_row();

                    ui.label(RichText::new(s.detail_save_path).small().color(p.text_secondary));
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(detail.output_folder.to_string_lossy().as_ref()).small(),
                        );
                        if subtle_button(ui, p, s.open_folder_btn).clicked() {
                            open_folder(&detail.output_folder);
                        }
                    });
                    ui.end_row();

                    ui.label(RichText::new(s.detail_downloaded).small().color(p.text_secondary));
                    ui.label(
                        RichText::new(format!(
                            "{} / {}",
                            format_bytes(detail.progress_bytes),
                            format_bytes(detail.total_bytes)
                        ))
                        .small(),
                    );
                    ui.end_row();

                    ui.label(RichText::new(s.detail_uploaded).small().color(p.text_secondary));
                    ui.label(
                        RichText::new(format!(
                            "{}  ({}: {})",
                            format_bytes(detail.uploaded_bytes),
                            s.detail_ratio,
                            format_ratio(detail.progress_bytes, detail.uploaded_bytes)
                        ))
                        .small(),
                    );
                    ui.end_row();

                    ui.label(RichText::new(s.detail_speed).small().color(p.text_secondary));
                    ui.label(
                        RichText::new(format!(
                            "↓ {}   ·   ↑ {}   ·   {}: {}",
                            format_speed_mbps(detail.down_speed_mbps),
                            format_speed_mbps(detail.up_speed_mbps),
                            s.detail_eta,
                            detail
                                .eta_seconds
                                .map(format_duration)
                                .unwrap_or_else(|| "—".to_owned())
                        ))
                        .small(),
                    );
                    ui.end_row();

                    ui.label(RichText::new(s.detail_pieces).small().color(p.text_secondary));
                    ui.label(
                        RichText::new(format!(
                            "{}   ·   Live: {} (Seeders: {}) · Connecting: {} · Seen: {}",
                            detail.total_pieces,
                            detail.live_peers,
                            detail.live_seeders,
                            detail.connecting_peers,
                            detail.seen_peers
                        ))
                        .small(),
                    );
                    ui.end_row();

                    if let Some(err) = &detail.error {
                        ui.label(RichText::new(s.detail_error).small().color(p.red));
                        ui.label(RichText::new(err).small().color(p.red));
                        ui.end_row();
                    }
                });
        });
    }

    fn render_detail_files(&mut self, ui: &mut egui::Ui, detail: &TorrentDetailSnapshot) {
        let s = self.strings();
        let p = self.palette();
        if detail.files.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(s.no_metadata_yet).color(p.text_secondary));
            });
            return;
        }

        let current_included: Vec<bool> = detail.files.iter().map(|f| f.included).collect();
        let draft = self
            .file_drafts
            .entry(detail.id)
            .or_insert_with(|| current_included.clone());
        if draft.len() != current_included.len() {
            *draft = current_included.clone();
        }
        let dirty = *draft != current_included;

        ui.horizontal(|ui| {
            if subtle_button(ui, p, s.select_all).clicked() {
                draft.fill(true);
            }
            if subtle_button(ui, p, s.select_none).clicked() {
                draft.fill(false);
            }
            let can_apply = dirty && draft.iter().any(|&v| v);
            if can_apply && primary_button(ui, p, s.apply_selection).clicked() {
                let only_files: HashSet<usize> = draft
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, &checked)| checked.then_some(idx))
                    .collect();
                self.engine.send(EngineCommand::UpdateOnlyFiles {
                    id: detail.id,
                    only_files,
                });
            }
        });
        ui.add_space(6.0);

        let avail = ui.available_height();
        TableBuilder::new(ui)
            .id_salt(("files_table", detail.id))
            .striped(true)
            .max_scroll_height(avail)
            .column(Column::exact(28.0))
            .column(Column::remainder().at_least(220.0))
            .column(Column::initial(90.0).at_least(70.0))
            .column(Column::initial(140.0).at_least(110.0))
            .header(22.0, |mut header| {
                header.col(|_| {});
                header.col(|ui| {
                    ui.label(RichText::new(s.file_col_name).small().color(p.text_secondary));
                });
                header.col(|ui| {
                    ui.label(RichText::new(s.file_col_size).small().color(p.text_secondary));
                });
                header.col(|ui| {
                    ui.label(
                        RichText::new(s.file_col_progress)
                            .small()
                            .color(p.text_secondary),
                    );
                });
            })
            .body(|body| {
                body.rows(24.0, detail.files.len(), |mut row| {
                    let f = &detail.files[row.index()];
                    row.col(|ui| {
                        if let Some(checked) = draft.get_mut(f.index) {
                            ui.checkbox(checked, "");
                        }
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(&f.name).small());
                    });
                    row.col(|ui| {
                        ui.label(
                            RichText::new(format_bytes(f.length))
                                .small()
                                .color(p.text_secondary),
                        );
                    });
                    row.col(|ui| {
                        let frac = if f.length == 0 {
                            1.0
                        } else {
                            (f.progress_bytes as f64 / f.length as f64).clamp(0.0, 1.0) as f32
                        };
                        ui.horizontal(|ui| {
                            ui.set_width(ui.available_width());
                            let bar_w = (ui.available_width() - 42.0).max(40.0);
                            ui.allocate_ui(Vec2::new(bar_w, 12.0), |ui| {
                                ui.add_space(4.0);
                                thin_progress_bar(ui, frac, p.accent, p.track_bg, 4.0);
                            });
                            ui.label(
                                RichText::new(format!("{:.0}%", frac * 100.0))
                                    .small()
                                    .color(p.text_secondary),
                            );
                        });
                    });
                });
            });
    }

    fn render_detail_peers(&mut self, ui: &mut egui::Ui, detail: &TorrentDetailSnapshot) {
        let s = self.strings();
        let p = self.palette();
        if detail.peers.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(s.no_peers_connected).color(p.text_secondary));
            });
            return;
        }

        let avail = ui.available_height();
        TableBuilder::new(ui)
            .id_salt(("peers_table", detail.id))
            .striped(true)
            .max_scroll_height(avail)
            .column(Column::initial(165.0).at_least(120.0))
            .column(Column::remainder().at_least(140.0))
            .column(Column::initial(70.0))
            .column(Column::initial(85.0))
            .column(Column::initial(95.0))
            .column(Column::initial(95.0))
            .header(22.0, |mut header| {
                for label in [
                    s.peer_col_addr,
                    s.peer_col_client,
                    s.peer_col_proto,
                    s.peer_col_state,
                    s.peer_col_down,
                    s.peer_col_up,
                ] {
                    header.col(|ui| {
                        ui.label(RichText::new(label).small().color(p.text_secondary));
                    });
                }
            })
            .body(|body| {
                body.rows(22.0, detail.peers.len(), |mut row| {
                    let peer = &detail.peers[row.index()];
                    row.col(|ui| {
                        ui.label(RichText::new(&peer.addr).monospace().small());
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(&peer.client).small());
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(&peer.proto).small().color(p.text_secondary));
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(&peer.state).small().color(p.text_secondary));
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(format_bytes(peer.fetched_bytes)).small());
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(format_bytes(peer.uploaded_bytes)).small());
                    });
                });
            });
    }

    fn render_torrent_list(&mut self, ui: &mut egui::Ui, snap: &EngineSnapshot) {
        let s = self.strings();
        let p = self.palette();

        if !snap.ready {
            ui.centered_and_justified(|ui| {
                if let Some(err) = &snap.init_error {
                    ui.label(RichText::new(err).color(p.red));
                } else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(s.engine_starting).color(p.text_secondary));
                    });
                }
            });
            return;
        }

        if snap.torrents.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(48.0);
                    ui.label(
                        RichText::new(s.empty_title)
                            .size(18.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new(s.empty_subtitle).color(p.text_secondary));
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, p, s.add_magnet_btn).clicked() {
                            self.open_add_magnet_modal();
                        }
                        if subtle_button(ui, p, s.add_torrent_btn).clicked() {
                            self.open_torrent_picker();
                        }
                    });
                });
            });
            return;
        }

        let query = self.search.trim().to_lowercase();
        let mut rows: Vec<&TorrentSummary> = snap
            .torrents
            .iter()
            .filter(|t| match self.filter {
                FilterTab::All => true,
                FilterTab::Downloading => matches!(
                    t.status,
                    TorrentStatusKind::Downloading | TorrentStatusKind::Initializing
                ),
                FilterTab::Seeding => t.status == TorrentStatusKind::Seeding,
                FilterTab::Paused => t.status == TorrentStatusKind::Paused,
                FilterTab::Error => t.status == TorrentStatusKind::Error,
            })
            .filter(|t| query.is_empty() || t.name.to_lowercase().contains(&query))
            .collect();

        rows.sort_by(|a, b| {
            let ord = match self.sort_by {
                SortBy::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SortBy::Progress => a.progress_fraction().total_cmp(&b.progress_fraction()),
                SortBy::Speed => a.down_speed_mbps.total_cmp(&b.down_speed_mbps),
                SortBy::Size => a.total_bytes.cmp(&b.total_bytes),
                SortBy::Status => status_rank(a.status).cmp(&status_rank(b.status)),
            };
            if self.sort_asc { ord } else { ord.reverse() }
        });

        // Minimal list header bar
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{} {}", rows.len(), s.torrents_unit))
                    .small()
                    .color(p.text_secondary),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let dir_icon = if self.sort_asc { "↑" } else { "↓" };
                if subtle_button(ui, p, dir_icon).clicked() {
                    self.sort_asc = !self.sort_asc;
                }

                let sort_label = match self.sort_by {
                    SortBy::Name => s.sort_name,
                    SortBy::Progress => s.sort_progress,
                    SortBy::Speed => s.sort_speed,
                    SortBy::Size => s.sort_size,
                    SortBy::Status => s.sort_status,
                };
                egui::ComboBox::from_id_salt("sort_combo")
                    .selected_text(format!("{}: {sort_label}", s.sort_by))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.sort_by, SortBy::Name, s.sort_name);
                        ui.selectable_value(&mut self.sort_by, SortBy::Progress, s.sort_progress);
                        ui.selectable_value(&mut self.sort_by, SortBy::Speed, s.sort_speed);
                        ui.selectable_value(&mut self.sort_by, SortBy::Size, s.sort_size);
                        ui.selectable_value(&mut self.sort_by, SortBy::Status, s.sort_status);
                    });
            });
        });

        ui.add_space(6.0);
        let hline = ui.available_rect_before_wrap();
        ui.painter().hline(
            hline.left()..=hline.right(),
            hline.top(),
            Stroke::new(1.0, p.hairline),
        );
        ui.add_space(6.0);

        if rows.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.label(
                        RichText::new(s.no_matches_title)
                            .size(16.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new(s.no_matches_subtitle).color(p.text_secondary));
                    if !self.search.is_empty() {
                        ui.add_space(10.0);
                        if subtle_button(ui, p, s.clear_search).clicked() {
                            self.search.clear();
                        }
                    }
                });
            });
            return;
        }

        let mut clicked_id: Option<usize> = None;
        let mut double_clicked_folder: Option<PathBuf> = None;
        let mut pending_cmd: Option<EngineCommand> = None;
        let mut pending_delete: Option<(usize, String, bool)> = None;
        let mut pending_copy: Option<String> = None;
        let mut pending_open: Option<PathBuf> = None;

        let total_rows = rows.len();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (idx, t) in rows.into_iter().enumerate() {
                    let selected = self.selected_id == Some(t.id);
                    let row_resp = render_torrent_row(
                        ui,
                        p,
                        s,
                        t,
                        selected,
                        idx + 1 < total_rows,
                        &mut pending_cmd,
                        &mut pending_open,
                    );

                    if row_resp.clicked() {
                        clicked_id = Some(t.id);
                    }
                    if row_resp.double_clicked() {
                        double_clicked_folder = Some(t.output_folder.clone());
                    }
                    row_resp.context_menu(|ui| {
                        if t.status == TorrentStatusKind::Paused {
                            if ui.button(s.resume_btn).clicked() {
                                pending_cmd = Some(EngineCommand::Resume(t.id));
                                ui.close();
                            }
                        } else if ui.button(s.pause_btn).clicked() {
                            pending_cmd = Some(EngineCommand::Pause(t.id));
                            ui.close();
                        }
                        if ui.button(s.open_folder_btn).clicked() {
                            pending_open = Some(t.output_folder.clone());
                            ui.close();
                        }
                        if ui.button(s.ctx_copy_hash).clicked() {
                            pending_copy = Some(t.info_hash.clone());
                            ui.close();
                        }
                        ui.separator();
                        if ui.button(s.remove_btn).clicked() {
                            pending_delete = Some((t.id, t.name.clone(), false));
                            ui.close();
                        }
                        if ui
                            .button(RichText::new(s.ctx_delete_with_files).color(p.red))
                            .clicked()
                        {
                            pending_delete = Some((t.id, t.name.clone(), true));
                            ui.close();
                        }
                    });
                }
            });

        if let Some(id) = clicked_id {
            self.select_torrent(Some(id));
        }
        if let Some(folder) = double_clicked_folder {
            open_folder(&folder);
        }
        if let Some(cmd) = pending_cmd {
            self.engine.send(cmd);
        }
        if let Some(folder) = pending_open {
            open_folder(&folder);
        }
        if let Some(hash) = pending_copy {
            ui.ctx().copy_text(hash);
            self.show_toast(s.copied_toast, false);
        }
        if let Some((id, name, delete_files)) = pending_delete {
            self.delete_modal = Some(DeleteModal {
                id,
                name,
                delete_files,
            });
        }
    }

    fn render_modals(&mut self, ctx: &egui::Context) {
        self.render_add_magnet_modal(ctx);
        self.render_preview_modal(ctx);
        self.render_delete_modal(ctx);
        self.render_settings_modal(ctx);
    }

    fn render_add_magnet_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.add_magnet_modal.take() else {
            return;
        };
        let s = self.strings();
        let p = self.palette();
        let mut keep_open = true;
        let mut cancel_clicked = false;
        let mut submit = false;

        egui::Window::new(s.modal_add_magnet_title)
            .open(&mut keep_open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(500.0)
            .show(ctx, |ui| {
                ui.label(RichText::new(s.magnet_input_label).small().color(p.text_secondary));
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::multiline(&mut modal.url)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .hint_text(s.magnet_input_hint),
                );
                ui.add_space(10.0);

                ui.label(RichText::new(s.save_folder_label).small().color(p.text_secondary));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut modal.folder)
                            .desired_width(ui.available_width() - 96.0),
                    );
                    if subtle_button(ui, p, s.browse_btn).clicked()
                        && let Some(dir) = rfd::FileDialog::new()
                            .set_directory(&modal.folder)
                            .pick_folder()
                    {
                        modal.folder = dir.to_string_lossy().into_owned();
                    }
                });
                ui.add_space(8.0);

                ui.checkbox(&mut modal.paused, s.start_paused_chk);
                ui.checkbox(&mut modal.choose_files, s.choose_files_chk);

                if let Some(err) = &modal.error {
                    ui.add_space(6.0);
                    ui.label(RichText::new(err).small().color(p.red));
                }

                if modal.loading {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(s.loading_metadata).small().color(p.text_secondary));
                    });
                }

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(6.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_submit = !modal.loading && !modal.url.trim().is_empty();
                    ui.add_enabled_ui(can_submit, |ui| {
                        if primary_button(ui, p, s.add_btn).clicked() {
                            submit = true;
                        }
                    });
                    if subtle_button(ui, p, s.cancel_btn).clicked() {
                        cancel_clicked = true;
                    }
                });
            });

        if cancel_clicked {
            keep_open = false;
        }

        if submit {
            let url = modal.url.trim().to_owned();
            let folder = PathBuf::from(modal.folder.trim());
            if modal.choose_files {
                modal.loading = true;
                modal.error = None;
                self.engine.send(EngineCommand::PreviewUrl {
                    url,
                    default_folder: folder,
                });
                self.add_magnet_modal = Some(modal);
            } else {
                self.engine.send(EngineCommand::QuickAddUrl {
                    url,
                    output_folder: folder,
                    paused: modal.paused,
                });
            }
        } else if keep_open {
            self.add_magnet_modal = Some(modal);
        }
    }

    fn render_preview_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.preview_modal.take() else {
            return;
        };
        let s = self.strings();
        let p = self.palette();
        let mut keep_open = true;
        let mut cancel_clicked = false;
        let mut confirm = false;

        egui::Window::new(s.modal_preview_title)
            .open(&mut keep_open)
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_size([560.0, 460.0])
            .show(ctx, |ui| {
                ui.label(RichText::new(&modal.preview.name).strong().size(15.0));
                ui.label(
                    RichText::new(&modal.preview.info_hash)
                        .monospace()
                        .small()
                        .color(p.text_muted),
                );
                ui.add_space(8.0);

                ui.label(RichText::new(s.save_folder_label).small().color(p.text_secondary));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut modal.folder)
                            .desired_width(ui.available_width() - 96.0),
                    );
                    if subtle_button(ui, p, s.browse_btn).clicked()
                        && let Some(dir) = rfd::FileDialog::new()
                            .set_directory(&modal.folder)
                            .pick_folder()
                    {
                        modal.folder = dir.to_string_lossy().into_owned();
                    }
                });
                ui.add_space(8.0);

                let selected_bytes: u64 = modal
                    .preview
                    .files
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| modal.selected.get(*i).copied().unwrap_or(false))
                    .map(|(_, f)| f.length)
                    .sum();
                let selected_count = modal.selected.iter().filter(|&&v| v).count();

                ui.horizontal(|ui| {
                    if subtle_button(ui, p, s.select_all).clicked() {
                        modal.selected.fill(true);
                    }
                    if subtle_button(ui, p, s.select_none).clicked() {
                        modal.selected.fill(false);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{}: {}/{} ({})",
                                s.selected_total_label,
                                selected_count,
                                modal.preview.files.len(),
                                format_bytes(selected_bytes)
                            ))
                            .small()
                            .color(p.text_secondary),
                        );
                    });
                });
                ui.add_space(6.0);
                ui.separator();

                let list_height = (ui.available_height() - 80.0).max(140.0);
                egui::ScrollArea::vertical()
                    .max_height(list_height)
                    .show(ui, |ui| {
                        for (idx, file) in modal.preview.files.iter().enumerate() {
                            if let Some(checked) = modal.selected.get_mut(idx) {
                                ui.horizontal(|ui| {
                                    ui.checkbox(checked, &file.name);
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format_bytes(file.length))
                                                    .color(p.text_secondary)
                                                    .small(),
                                            );
                                        },
                                    );
                                });
                            }
                        }
                    });

                ui.separator();
                ui.add_space(4.0);
                ui.checkbox(&mut modal.paused, s.start_paused_chk);
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(selected_count > 0, |ui| {
                        if primary_button(ui, p, s.start_download_btn).clicked() {
                            confirm = true;
                        }
                    });
                    if subtle_button(ui, p, s.cancel_btn).clicked() {
                        cancel_clicked = true;
                    }
                });
            });

        if cancel_clicked {
            keep_open = false;
        }

        if confirm {
            let all_selected = modal.selected.iter().all(|&v| v);
            let only_files = if all_selected {
                None
            } else {
                Some(
                    modal
                        .preview
                        .files
                        .iter()
                        .enumerate()
                        .filter_map(|(i, f)| {
                            modal
                                .selected
                                .get(i)
                                .copied()
                                .unwrap_or(false)
                                .then_some(f.index)
                        })
                        .collect(),
                )
            };
            self.engine.send(EngineCommand::AddFromPreview {
                torrent_bytes: modal.preview.torrent_bytes,
                output_folder: PathBuf::from(modal.folder.trim()),
                only_files,
                paused: modal.paused,
                seen_peers: Some(modal.preview.seen_peers),
            });
        } else if keep_open {
            self.preview_modal = Some(modal);
        }
    }

    fn render_delete_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.delete_modal.take() else {
            return;
        };
        let s = self.strings();
        let p = self.palette();
        let mut keep_open = true;
        let mut cancel_clicked = false;
        let mut confirm = false;

        egui::Window::new(s.modal_delete_title)
            .open(&mut keep_open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.label(RichText::new(s.delete_prompt).color(p.text_secondary));
                ui.add_space(6.0);
                ui.label(RichText::new(&modal.name).strong());
                ui.add_space(10.0);
                ui.checkbox(&mut modal.delete_files, s.delete_files_chk);
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(6.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if destructive_button(ui, p, s.confirm_delete_btn).clicked() {
                        confirm = true;
                    }
                    if subtle_button(ui, p, s.cancel_btn).clicked() {
                        cancel_clicked = true;
                    }
                });
            });

        if cancel_clicked {
            keep_open = false;
        }

        if confirm {
            if self.selected_id == Some(modal.id) {
                self.selected_id = None;
            }
            self.engine.send(EngineCommand::Delete {
                id: modal.id,
                delete_files: modal.delete_files,
            });
        } else if keep_open {
            self.delete_modal = Some(modal);
        }
    }

    fn render_settings_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.settings_modal.take() else {
            return;
        };
        let s = self.strings();
        let p = self.palette();
        let mut keep_open = true;
        let mut cancel_clicked = false;
        let mut save = false;

        egui::Window::new(s.modal_settings_title)
            .open(&mut keep_open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(480.0)
            .show(ctx, |ui| {
                ui.label(RichText::new(s.settings_default_dir).small().color(p.text_secondary));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut modal.download_dir)
                            .desired_width(ui.available_width() - 96.0),
                    );
                    if subtle_button(ui, p, s.browse_btn).clicked()
                        && let Some(dir) = rfd::FileDialog::new()
                            .set_directory(&modal.download_dir)
                            .pick_folder()
                    {
                        modal.download_dir = dir.to_string_lossy().into_owned();
                    }
                });
                ui.add_space(12.0);

                egui::Grid::new("settings_grid")
                    .num_columns(2)
                    .spacing([16.0, 10.0])
                    .show(ui, |ui| {
                        ui.label(s.settings_dl_limit);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut modal.download_limit_kib)
                                    .desired_width(90.0),
                            );
                            ui.label(
                                RichText::new(s.settings_unlimited_hint)
                                    .color(p.text_secondary)
                                    .small(),
                            );
                        });
                        ui.end_row();

                        ui.label(s.settings_ul_limit);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut modal.upload_limit_kib)
                                    .desired_width(90.0),
                            );
                            ui.label(
                                RichText::new(s.settings_unlimited_hint)
                                    .color(p.text_secondary)
                                    .small(),
                            );
                        });
                        ui.end_row();

                        ui.label(s.settings_listen_port);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut modal.listen_port)
                                    .desired_width(90.0),
                            );
                            ui.label(
                                RichText::new(s.settings_auto_port_hint)
                                    .color(p.text_secondary)
                                    .small(),
                            );
                        });
                        ui.end_row();

                        ui.label(s.settings_language);
                        segmented_control(
                            ui,
                            p,
                            &mut modal.language,
                            &[(Language::Vi, "Tiếng Việt"), (Language::En, "English")],
                        );
                        ui.end_row();

                        ui.label(s.settings_theme);
                        segmented_control(
                            ui,
                            p,
                            &mut modal.theme,
                            &[
                                (ThemeMode::Dark, s.theme_dark_label),
                                (ThemeMode::Light, s.theme_light_label),
                            ],
                        );
                        ui.end_row();
                    });

                ui.add_space(10.0);
                ui.checkbox(&mut modal.enable_dht, s.settings_enable_dht);
                ui.checkbox(&mut modal.enable_upnp, s.settings_enable_upnp);

                ui.add_space(8.0);
                ui.label(
                    RichText::new(s.settings_restart_note)
                        .color(p.text_muted)
                        .small(),
                );
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, p, s.save_btn).clicked() {
                        save = true;
                    }
                    if subtle_button(ui, p, s.cancel_btn).clicked() {
                        cancel_clicked = true;
                    }
                });
            });

        if cancel_clicked {
            keep_open = false;
        }

        if save {
            let dl_limit = modal.download_limit_kib.trim().parse::<u32>().unwrap_or(0);
            let ul_limit = modal.upload_limit_kib.trim().parse::<u32>().unwrap_or(0);
            let port = modal.listen_port.trim().parse::<u16>().unwrap_or(0);

            self.settings.download_dir = PathBuf::from(modal.download_dir.trim());
            self.settings.download_limit_kib = dl_limit;
            self.settings.upload_limit_kib = ul_limit;
            self.settings.listen_port = port;
            self.settings.enable_dht = modal.enable_dht;
            self.settings.enable_upnp = modal.enable_upnp;
            self.settings.language = modal.language;
            self.settings.theme = modal.theme;

            theme::apply_mac_theme(ctx, self.settings.theme);
            self.engine.send(EngineCommand::UpdateLimits {
                download_kib: dl_limit,
                upload_kib: ul_limit,
            });
            if let Err(err) = self.settings.save() {
                self.show_toast(format!("Failed to save settings: {err}"), true);
            }
        } else if keep_open {
            self.settings_modal = Some(modal);
        }
    }
}

impl eframe::App for TorrentApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.process_events();
        let snap = self.engine.snapshot();
        self.process_startup_args(snap.ready);

        let p = self.palette();
        self.render_top_toolbar(ui, &snap);
        self.render_status_bar(ui, &snap);
        self.render_sidebar(ui, &snap);
        self.render_detail_panel(ui, &snap);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.canvas_bg)
                    .inner_margin(Margin::symmetric(16, 12)),
            )
            .show(ui, |ui| {
                self.render_torrent_list(ui, &snap);
            });

        let ctx = ui.ctx().clone();
        self.render_modals(&ctx);
        self.handle_drag_and_drop(&ctx);
    }

    fn on_exit(&mut self) {
        let _ = self.settings.save();
        self.engine.shutdown();
    }
}

#[allow(clippy::too_many_arguments)]
fn render_torrent_row(
    ui: &mut egui::Ui,
    p: MacPalette,
    s: &'static Strings,
    t: &TorrentSummary,
    selected: bool,
    draw_divider: bool,
    pending_cmd: &mut Option<EngineCommand>,
    pending_open: &mut Option<PathBuf>,
) -> egui::Response {
    let frac = t.progress_fraction();
    let (st_label, st_fg, st_bg) = status_colors(t.status, s, p);
    let row_width = ui.available_width();

    let bg_rect = egui::Rect::from_min_size(ui.cursor().min, Vec2::new(row_width, 66.0));
    let hovered = ui.rect_contains_pointer(bg_rect);
    let row_fill = if selected {
        p.row_selected
    } else if hovered {
        p.row_hover
    } else {
        Color32::TRANSPARENT
    };

    let scope_resp = ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(("torrent_row", t.id))
            .sense(Sense::click()),
        |ui| {
            egui::Frame::new()
                .fill(row_fill)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 9))
                .show(ui, |ui| {
                    ui.set_width((row_width - 24.0).max(120.0));

                    // Line 1: Name + Status pill + inline quick actions
                    ui.horizontal(|ui| {
                        let controls_reserve = 220.0;
                        let name_width = (ui.available_width() - controls_reserve).max(120.0);
                        ui.allocate_ui(Vec2::new(name_width, 20.0), |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&t.name)
                                        .strong()
                                        .color(p.text_primary),
                                )
                                .truncate(),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("↗")
                                            .color(p.text_secondary)
                                            .small(),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE),
                                )
                                .on_hover_text(s.open_folder_btn)
                                .clicked()
                            {
                                *pending_open = Some(t.output_folder.clone());
                            }

                            let (action_icon, action_tip) = if t.status == TorrentStatusKind::Paused
                            {
                                ("▶", s.resume_btn)
                            } else {
                                ("⏸", s.pause_btn)
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(action_icon)
                                            .color(p.text_secondary)
                                            .small(),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE),
                                )
                                .on_hover_text(action_tip)
                                .clicked()
                            {
                                *pending_cmd = Some(if t.status == TorrentStatusKind::Paused {
                                    EngineCommand::Resume(t.id)
                                } else {
                                    EngineCommand::Pause(t.id)
                                });
                            }

                            status_pill(ui, st_label, st_fg, st_bg);
                        });
                    });

                    ui.add_space(5.0);

                    // Line 2: Thin capsule progress bar
                    thin_progress_bar(ui, frac, st_fg, p.track_bg, 5.0);

                    ui.add_space(5.0);

                    // Line 3: Compact metrics
                    ui.horizontal(|ui| {
                        let left_meta = format!(
                            "{} / {} ({:.1}%)  ·  ↓ {}  ·  ↑ {}",
                            format_bytes(t.progress_bytes),
                            format_bytes(t.total_bytes),
                            frac * 100.0,
                            format_speed_mbps(t.down_speed_mbps),
                            format_speed_mbps(t.up_speed_mbps),
                        );
                        ui.label(RichText::new(left_meta).small().color(p.text_secondary));

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let right_meta = if t.finished {
                                format!(
                                    "Ratio {}  ·  {} {}",
                                    format_ratio(t.progress_bytes, t.uploaded_bytes),
                                    t.live_peers,
                                    s.col_peers
                                )
                            } else {
                                let eta = t
                                    .eta_seconds
                                    .map(format_duration)
                                    .unwrap_or_else(|| "—".to_owned());
                                format!(
                                    "{eta}  ·  {}/{} {}",
                                    t.live_peers, t.seen_peers, s.col_peers
                                )
                            };
                            ui.label(RichText::new(right_meta).small().color(p.text_muted));
                        });
                    });
                });
        },
    );

    let rect = scope_resp.response.rect;
    if draw_divider && !selected && !hovered {
        ui.painter().hline(
            rect.left() + 12.0..=rect.right() - 12.0,
            rect.bottom(),
            Stroke::new(1.0, p.hairline),
        );
    }

    scope_resp.response
}

fn paint_vertical_hairline(ui: &mut egui::Ui, color: Color32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, height), Sense::hover());
    ui.painter()
        .vline(rect.center().x, rect.top()..=rect.bottom(), Stroke::new(1.0, color));
}

fn status_rank(status: TorrentStatusKind) -> u8 {
    match status {
        TorrentStatusKind::Downloading => 0,
        TorrentStatusKind::Initializing => 1,
        TorrentStatusKind::Seeding => 2,
        TorrentStatusKind::Paused => 3,
        TorrentStatusKind::Error => 4,
    }
}

fn status_colors(
    status: TorrentStatusKind,
    s: &'static Strings,
    p: MacPalette,
) -> (&'static str, Color32, Color32) {
    match status {
        TorrentStatusKind::Initializing => (s.status_initializing, p.amber, p.pill_amber),
        TorrentStatusKind::Downloading => (s.status_downloading, p.accent, p.pill_blue),
        TorrentStatusKind::Seeding => (s.status_seeding, p.green, p.pill_green),
        TorrentStatusKind::Paused => (s.status_paused, p.text_secondary, p.pill_gray),
        TorrentStatusKind::Error => (s.status_error, p.red, p.pill_red),
    }
}

fn open_folder(path: &Path) {
    let target = if path.exists() {
        path
    } else {
        path.parent().unwrap_or(path)
    };
    let _ = open::that(target);
}
