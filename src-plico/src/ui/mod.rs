mod dialogs;
mod library;
mod pages;
mod plugin_editor;
mod settings_options;
mod storage;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::mpsc,
};

use plico::{
    ModalState, Theme,
    prelude::*,
    widgets::{Toast, ToastHost, ToastKind},
};
use plico_desktop::{HostView, WakeCallback};

use crate::{
    backend::{Backend, Message, SaveAction},
    catalog::{self, Catalog, Game},
    covers::{Cover, CoverCache, Picture},
    icons,
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Games,
    Plugins,
    Statistics,
    Settings,
}

struct CoverUpdate(u32, Option<String>, Cover);

struct CoverJob {
    id: u32,
    url: Option<String>,
    paths: Vec<PathBuf>,
}

pub struct Manager {
    catalog: Catalog,
    page: Page,
    dark: bool,
    chinese: bool,
    sort: usize,
    library_order: library::LibraryOrder,
    settings_tab: usize,
    stat_range: usize,
    stat_date: Option<chrono::NaiveDate>,
    stat_game: Option<u32>,
    stat_game_picker: PopoverState,
    stat_period: Option<pages::StatisticsPeriod>,
    plugin_enabled: [bool; 8],
    expanded_plugin: Option<usize>,
    plugin_defaults: Option<plugin_editor::PluginDraft>,
    dialog: dialogs::Dialog,
    modal: ModalState,
    cover_cache: CoverCache,
    cover_updates: mpsc::Receiver<CoverUpdate>,
    cover_tx: Option<mpsc::Sender<CoverUpdate>>,
    cover_jobs: Vec<CoverJob>,
    backend: Option<Backend>,
    tray: Option<plico_desktop::desktop::DesktopClient>,
    archives: Option<(
        u32,
        Vec<galgame_core::archive::ArchiveInfo>,
        Vec<galgame_core::archive::ArchiveInfo>,
    )>,
    status: Option<String>,
    toasts: ToastHost,
    confirm_archive: Option<SaveAction>,
    rename_archive: Option<dialogs::RenameArchive>,
    steam_games: Option<Vec<galgame_core::steam::SteamGameEntry>>,
    steam_covers: HashMap<u32, Option<Cover>>,
    storage_editor: Option<storage::StorageEditor>,
    device_editor: Option<pages::DeviceEditor>,
    file_effects: plico_platform::effect::EffectQueue,
    picker: Option<(plico_platform::effect::EffectId, dialogs::Picker)>,
    cover_request: u64,
    pending_launch: std::collections::HashSet<u32>,
}

impl Manager {
    pub fn new(catalog: Catalog, config: Option<&Path>) -> Self {
        let base = config
            .and_then(Path::parent)
            .unwrap_or_else(|| Path::new("."));
        let mut local_paths: HashMap<_, _> = catalog.cover_paths(base).into_iter().collect();
        let cover_jobs = catalog
            .games
            .iter()
            .map(|game| CoverJob {
                id: game.id,
                url: game.image_url.clone(),
                paths: local_paths.remove(&game.id).unwrap_or_default(),
            })
            .collect();
        let (cover_tx, cover_updates) = mpsc::channel();
        let chinese = !catalog.settings.appearance.language.starts_with("en");
        let dark = catalog.settings.appearance.theme != "light";
        let stat_date = catalog
            .games
            .iter()
            .flat_map(|game| game.daily_playtime.keys())
            .filter_map(|date| date.parse().ok())
            .max();
        Self {
            catalog,
            page: Page::Games,
            dark,
            chinese,
            sort: 0,
            library_order: library::LibraryOrder::default(),
            settings_tab: 0,
            stat_range: 1,
            stat_date,
            stat_game: None,
            stat_game_picker: PopoverState::default(),
            stat_period: None,
            plugin_enabled: [true; 8],
            expanded_plugin: None,
            plugin_defaults: None,
            dialog: Default::default(),
            modal: Default::default(),
            cover_cache: CoverCache::new(
                config.and_then(Path::parent).map(|path| path.join("cache")),
            ),
            cover_updates,
            cover_tx: Some(cover_tx),
            cover_jobs,
            backend: None,
            tray: None,
            archives: None,
            status: None,
            toasts: ToastHost::default(),
            confirm_archive: None,
            rename_archive: None,
            steam_games: None,
            steam_covers: HashMap::new(),
            storage_editor: None,
            device_editor: None,
            file_effects: Default::default(),
            picker: None,
            cover_request: 0,
            pending_launch: Default::default(),
        }
    }

    pub fn connect(&mut self, backend: Backend) {
        self.storage_editor = Some(storage::StorageEditor::new(
            galgame_core::db::CONFIG.lock().settings.storage.clone(),
        ));
        self.backend = Some(backend);
        self.load_plugin_state();
    }

    pub fn isolate_demo_thumbnails(&mut self) {
        self.cover_cache.isolate_sources();
    }

    pub fn connect_tray(&mut self, client: plico_desktop::desktop::DesktopClient) {
        self.tray = Some(client);
    }

    fn load_plugin_state(&mut self) {
        if self.backend.is_some() {
            let config = galgame_core::db::CONFIG.lock();
            let p = &config.plugin_metadatas;
            self.plugin_enabled = [
                p.execute.enabled,
                p.auto_upload.enabled,
                p.game_wrapper.enabled,
                p.locale_emulator.enabled,
                p.translator.enabled,
                p.voice_speedup.enabled,
                p.voice_zerointerrupt.enabled,
                p.wine.enabled,
            ];
        }
    }

    fn refresh_catalog(&mut self) {
        let Some(backend) = &self.backend else { return };
        match backend.catalog() {
            Ok(mut next) => {
                let mut prior: std::collections::HashMap<_, _> = self
                    .catalog
                    .games
                    .drain(..)
                    .map(|game| (game.id, game))
                    .collect();
                for game in &mut next.games {
                    if let Some(old) = prior.remove(&game.id)
                        && game.image_url == old.image_url
                    {
                        game.cover = old.cover;
                    } else {
                        backend.cover(game);
                    }
                }
                if self.catalog.settings.appearance.theme != next.settings.appearance.theme {
                    self.dark = next.settings.appearance.theme != "light";
                }
                if self.catalog.settings.appearance.language != next.settings.appearance.language {
                    self.chinese = !next.settings.appearance.language.starts_with("en");
                }
                self.catalog = next;
                self.library_order.invalidate();
                self.stat_period = None;
                if self
                    .device_editor
                    .as_ref()
                    .is_some_and(|editor| !editor.is_dirty())
                {
                    self.device_editor = None;
                }
                self.load_plugin_state();
            },
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    pub(super) fn notify(&mut self, text: impl Into<String>, kind: ToastKind) {
        let message = text.into();
        let mut toast = Toast::message(message.clone());
        toast.kind = kind;
        self.toasts.add(toast);
        if matches!(kind, ToastKind::Error) {
            self.status = Some(message);
        }
    }

    pub(super) fn notify_error(&mut self, text: impl Into<String>) {
        self.notify(text, ToastKind::Error);
    }

    pub(super) fn notify_success(&mut self, text: impl Into<String>) {
        self.notify(text, ToastKind::Success);
    }
}

fn sidebar_width(width: f32) -> f32 {
    if width < 768. { 64. } else { 132. }
}

pub(super) fn tr(chinese: bool, zh: &'static str, en: &'static str) -> &'static str {
    if chinese { zh } else { en }
}

pub(super) fn card_surface(dark: bool) -> Color {
    if dark { Color::Literal(0x1f2937) } else { Color::Literal(0xffffff) }
}

pub(super) fn subtle_surface(dark: bool) -> Color {
    if dark { Color::Literal(0x111827) } else { Color::Literal(0xf8fafc) }
}

pub(super) const CONTROL_H: f32 = 32.;

pub(super) fn subtle_border(dark: bool) -> Color {
    if dark { Color::Literal(0x374151) } else { Color::Literal(0xe5e7eb) }
}

#[derive(Clone, Copy)]
pub(super) enum ButtonTone {
    Default,
    Primary,
    Danger,
}

fn compact_button_style(style: &mut Style) {
    style.height(CONTROL_H).padding_y(0.);
}

fn icon_label_style(style: &mut Style, color: Color) {
    style.font_size(12).color(color);
}

#[component]
pub(super) fn icon_text_button(
    cx: &mut UiContext,
    asset: &SvgAsset,
    label: &str,
    tone: ButtonTone,
    disabled: bool,
) -> bool {
    let fg = match tone {
        ButtonTone::Default => Color::Foreground,
        ButtonTone::Primary => Color::OnAccent,
        ButtonTone::Danger => Color::Danger,
    };
    button(cx)
        .aria_label(label)
        .style(compact_button_style)
        .disabled(disabled)
        .when(matches!(tone, ButtonTone::Primary), |button| {
            button.primary()
        })
        .when(matches!(tone, ButtonTone::Danger), |button| {
            button.color(fg)
        })
        .children(|cx| {
            row(cx).height_percent(100.).align(Align::Center).gap(6.)
                + |cx| {
                    icon(cx, asset).size(14., 14.).color(fg);
                    text(cx, label)
                        .style(|style| icon_label_style(style, fg))
                        .no_wrap();
                };
        })
        .clicked()
}

#[component]
pub(super) fn plain_button(cx: &mut UiContext, label: &str, disabled: bool) -> bool {
    button(cx)
        .text(label)
        .style(compact_button_style)
        .disabled(disabled)
        .clicked()
}

#[component]
#[rustfmt::skip]
pub(super) fn icon_segmented(
    cx: &mut UiContext,
    selected: &mut usize,
    options: &[(&SvgAsset, &str)],
    dark: bool,
    compact: bool,
) -> bool {
    let track_bg = Color::Literal(if dark { 0x111827 } else { 0xe5e7eb });
    let track_padding = 2.;
    // Tooltip anchors size to their content, so percentage heights cannot fill the track.
    let segment_height = CONTROL_H - 2. * track_padding;
    segmented_base(cx, selected, options.len()).track(|t| {
        t.height(CONTROL_H).padding(track_padding).gap(2.).radius(8.).background(track_bg)
    }).children(|cx, segments| {
        for (index, &(asset, label)) in options.iter().enumerate() {
            let active = segments.selected() == index;
            cx.keyed(index as u64, |cx| {
                tooltip(cx, label).children(|cx| {
                    segments.segment(cx, index, label).style(|btn| btn.height(segment_height).padding(0.).radius(6.))
                        .children(|cx| {
                        let hovered = cx.hovered();
                        let bg = if active {
                            Color::Literal(if dark { 0x4b5563 } else { 0xffffff })
                        } else if hovered {
                            Color::Literal(if dark { 0x374151 } else { 0xd1d5db })
                        } else {
                            Color::Surface
                        };
                        let bg_alpha = if active {
                            1.
                        } else if hovered { 0.5 } else { 0. };
                        let fg = if active {
                            Color::Literal(if dark { 0x93c5fd } else { 0x2563eb })
                        } else if hovered { Color::Foreground } else { Color::Muted };
                        row(cx).style(|style| {
                            style.height(segment_height).padding_x(if compact { 8. } else { 10. }).radius(6.)
                                .gap(5.).align(Align::Center).background(bg).background_alpha(bg_alpha)
                                .transition(140);
                            if active {
                                style.elevation(plico::Elevation::SUBTLE);
                            }
                        }) + |cx|
                        {
                            icon(cx, asset).size(14., 14.).color(fg);
                            if !compact {
                                text(cx, label).style(|style| icon_label_style(style, fg)).weight(550)
                                    .no_wrap();
                            }
                        };
                    });
                });
            });
        }
    })
}

impl HostView for Manager {
    fn theme(&self) -> Theme {
        let metrics = Metrics {
            control_height: CONTROL_H as u16,
            radius: 8,
            ..Metrics::default()
        };
        if self.dark {
            Theme {
                foreground: 0xf3f4f6,
                surface: 0x1e293b,
                panel: 0x334155,
                control: 0x263447,
                control_hover: 0x3b4c63,
                control_pressed: 0x475569,
                border: 0x3b4a5e,
                muted: 0x94a3b8,
                accent: 0x2563eb,
                accent_hover: 0x3b82f6,
                accent_pressed: 0x1d4ed8,
                on_accent: 0xffffff,
                selection: 0x1e3a5f,
                info: 0x60a5fa,
                success: 0x34d399,
                warning: 0xfbbf24,
                danger: 0xf87171,
                metrics,
                ..Theme::dark()
            }
        } else {
            Theme {
                foreground: 0x111827,
                surface: 0xffffff,
                panel: 0xffffff,
                control: 0xf1f5f9,
                control_hover: 0xe2e8f0,
                control_pressed: 0xcbd5e1,
                border: 0xe2e8f0,
                muted: 0x64748b,
                accent: 0x2563eb,
                accent_hover: 0x1d4ed8,
                accent_pressed: 0x1e40af,
                on_accent: 0xffffff,
                selection: 0xdbeafe,
                info: 0x1d4ed8,
                success: 0x10b981,
                warning: 0xd97706,
                danger: 0xdc2626,
                metrics,
                ..Theme::light()
            }
        }
    }

    fn take_effect(&mut self) -> Option<plico_platform::effect::EffectRequest> {
        self.file_effects.pop()
    }

    fn complete_effect(&mut self, completion: plico_platform::effect::EffectCompletion) -> bool {
        if self
            .picker
            .as_ref()
            .is_some_and(|(id, _)| *id == completion.id)
        {
            let (_, picker) = self.picker.take().expect("matching file picker");
            return self.apply_picker(picker, completion.result);
        }
        false
    }

    fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.cover_cache.start(wake.clone());
        if let Some(backend) = &self.backend {
            backend.register_wake(wake.clone());
        }
        let Some(tx) = self.cover_tx.take() else {
            return;
        };
        let jobs = std::mem::take(&mut self.cover_jobs);
        if jobs.is_empty() {
            return;
        }
        let request_cover = self.backend.as_ref().map(Backend::cover_requester);
        std::thread::spawn(move || {
            for CoverJob { id, url, paths } in jobs {
                if let Some(asset) = Cover::find(&paths) {
                    if tx.send(CoverUpdate(id, url, asset)).is_err() {
                        break;
                    }
                    wake();
                } else if let (Some(request_cover), Some(url)) = (&request_cover, url)
                    && (url.starts_with("https://") || url.starts_with("http://"))
                {
                    request_cover(id, url);
                }
            }
        });
    }

    fn poll_updates(&mut self) -> bool {
        if let Some(tray) = &self.tray {
            while let Some(event) = tray.try_recv() {
                if let plico_desktop::desktop::DesktopEvent::Menu { id, .. } = event
                    && id == "upload"
                    && let Some(backend) = &self.backend
                {
                    backend.sync_config(true, true);
                }
            }
        }
        let mut changed = self.cover_cache.poll();
        for CoverUpdate(id, url, asset) in self.cover_updates.try_iter() {
            if let Some(game) = self
                .catalog
                .games
                .iter_mut()
                .find(|game| game.id == id && game.image_url == url)
            {
                game.cover = Some(asset);
                changed = true;
            }
        }
        let messages: Vec<_> = self
            .backend
            .as_ref()
            .map(|backend| backend.messages().collect())
            .unwrap_or_default();
        for message in messages {
            match message {
                Message::CatalogChanged => self.refresh_catalog(),
                Message::RemoteConfigApplied => {
                    let storage = galgame_core::db::CONFIG.lock().settings.storage.clone();
                    self.storage_editor = Some(storage::StorageEditor::new(storage));
                },
                Message::GameState(id) => {
                    self.pending_launch.remove(&id);
                },
                Message::Status(text) => {
                    let lower = text.to_lowercase();
                    let kind = if lower.contains("fail")
                        || lower.contains("error")
                        || text.contains("失败")
                        || text.contains("错误")
                    {
                        ToastKind::Error
                    } else if lower.contains("saved")
                        || lower.contains("complete")
                        || lower.contains("success")
                        || lower.contains("uploaded")
                        || lower.contains("updated")
                        || text.contains("成功")
                        || text.contains("已保存")
                        || text.contains("已完成")
                    {
                        ToastKind::Success
                    } else {
                        ToastKind::Info
                    };
                    self.notify(text, kind);
                },
                Message::Steam(games) => self.steam_games = Some(games),
                Message::SteamCover(appid, cover) => {
                    self.steam_covers.insert(appid, cover);
                },
                Message::Cover(id, url, asset) => {
                    if let Some(game) = self
                        .catalog
                        .games
                        .iter_mut()
                        .find(|game| game.id == id && game.image_url.as_deref() == Some(&url))
                    {
                        game.cover = Some(asset);
                    }
                },
                Message::CoverSearch(request, result) => self.apply_cover_search(request, result),
                Message::Archives { id, local, remote } => {
                    if matches!(self.dialog, dialogs::Dialog::Saves(current) if current == id) {
                        self.archives = Some((id, local, remote));
                    }
                },
            }
            changed = true;
        }
        changed
    }

    #[component]
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext) {
        let compact = cx.viewport_width() < 768.;
        let sidebar_width = sidebar_width(cx.viewport_width());
        let sidebar_bg = Color::Literal(if self.dark { 0x0f172a } else { 0xf8fafc });
        let sidebar_border = Color::Literal(if self.dark { 0x1e293b } else { 0xe2e8f0 });
        row(cx).width_percent(100.).height_percent(100.).background(Color::Surface) + |cx| {
            column(cx).width(sidebar_width).height_percent(100.).padding_x(12.).padding_y(16.).gap(8.)
                .background(sidebar_bg).border_right(1., sidebar_border) + |cx|
            {
                self.sidebar(cx, compact);
            };
            animated_switch(cx, self.page, |cx, page, _exiting| match page {
                Page::Games => self.games(cx),
                Page::Plugins => self.plugins(cx),
                Page::Statistics => self.statistics(cx),
                Page::Settings => self.settings(cx),
            });
        };
        self.show_dialog(cx);
        toast_viewport(cx, &mut self.toasts);
    }
}

impl Manager {
    #[component]
    #[rustfmt::skip]
    fn sidebar(&mut self, cx: &mut UiContext, compact: bool) {
        let entries = [
            (
                Page::Games,
                &icons::GAMEPAD_2,
                tr(self.chinese, "游戏", "Games"),
            ),
            (
                Page::Plugins,
                &icons::PUZZLE,
                tr(self.chinese, "插件", "Plugins"),
            ),
            (
                Page::Statistics,
                &icons::CHART_NO_AXES_COLUMN,
                tr(self.chinese, "统计", "Statistics"),
            ),
            (
                Page::Settings,
                &icons::SETTINGS,
                tr(self.chinese, "设置", "Settings"),
            ),
        ];
        let dark = self.dark;
        for (page, asset, label) in entries {
            cx.keyed(page as u64, |cx| {
                let active = self.page == page;
                let clicked = button_base(cx, label)
                    .width_percent(100.)
                    .height(42.)
                    .radius(8.)
                    .transition(150)
                    .children(|cx| {
                        let hovered = cx.hovered();
                        let bg = if active {
                            Color::Selection
                        } else if hovered {
                            Color::Literal(if dark { 0x1e293b } else { 0xe2e8f0 })
                        } else {
                            Color::Surface
                        };
                        let bg_alpha = if active || hovered { 1. } else { 0. };
                        let fg = if active {
                            Color::Info
                        } else if hovered {
                            Color::Foreground
                        } else {
                            Color::Muted
                        };
                        row(cx)
                            .width_percent(100.)
                            .height_percent(100.)
                            .radius(8.)
                            .padding_x(if compact { 0. } else { 12. })
                            .align(Align::Center)
                            .justify(if compact { Justify::Center } else { Justify::Start })
                            .gap(10.)
                            .background(bg)
                            .background_alpha(bg_alpha)
                            .transition(150)
                            + |cx| {
                                icon(cx, asset).size(20., 20.).color(fg);
                                if !compact {
                                    text(cx, label).font_size(14).weight(550).color(fg).no_wrap();
                                }
                            };
                    })
                    .response
                    .clicked();
                if clicked {
                    self.page = page;
                }
            });
        }
    }
}

pub fn sample_catalog() -> Catalog {
    let games = (0..8)
        .map(|index| {
            let name = [
                "星海来信",
                "雨后的车站",
                "白昼旅人",
                "未寄出的明信片",
                "晴空纪事",
                "风里的约定",
                "群青航线",
                "旧日回声",
            ][index];
            Game {
                id: index as u32,
                name: name.into(),
                use_time: (index as i64 * 7340 + 980, 0),
                excutable_path: Some(format!("games/{index}/game.exe")),
                last_played_time: Some(format!("2026-11-{:02}T19:30:00Z", index + 10)),
                daily_playtime: (0..4)
                    .map(|day| {
                        (
                            format!("2026-11-{:02}", (index * 2 + day * 3) % 26 + 1),
                            750 + index as u32 * day as u32 * 295,
                        )
                    })
                    .collect(),
                ..Game::default()
            }
        })
        .collect();
    Catalog {
        games,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests;
