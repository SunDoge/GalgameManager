mod dialogs;
mod library;
mod pages;
mod settings_options;
mod storage;

use crate::{
    backend::{Backend, Message, SaveAction},
    catalog::{self, Catalog, Game},
    icons,
};
use plico::{ImageAsset, ModalState, Theme, prelude::*};
use plico_desktop::{HostView, WakeCallback};
use std::{path::Path, sync::mpsc};

#[derive(Clone, Copy, Default, PartialEq)]
enum Page {
    #[default]
    Games,
    Plugins,
    Statistics,
    Settings,
}

struct CoverUpdate(u32, ImageAsset);

pub struct Manager {
    catalog: Catalog,
    page: Page,
    dark: bool,
    chinese: bool,
    sort: usize,
    settings_tab: usize,
    stat_range: usize,
    stat_date: Option<chrono::NaiveDate>,
    stat_game: Option<u32>,
    stat_game_picker: PopoverState,
    plugin_enabled: [bool; 8],
    expanded_plugin: Option<usize>,
    dialog: dialogs::Dialog,
    modal: ModalState,
    cover_updates: mpsc::Receiver<CoverUpdate>,
    cover_tx: Option<mpsc::Sender<CoverUpdate>>,
    cover_jobs: Vec<(u32, Vec<std::path::PathBuf>)>,
    backend: Option<Backend>,
    tray: Option<plico_desktop::desktop::DesktopClient>,
    archives: Option<(
        u32,
        Vec<galgame_core::archive::ArchiveInfo>,
        Vec<galgame_core::archive::ArchiveInfo>,
    )>,
    status: Option<String>,
    confirm_archive: Option<SaveAction>,
    rename_archive: Option<dialogs::RenameArchive>,
    steam_games: Option<Vec<galgame_core::steam::SteamGameEntry>>,
    storage_editor: Option<storage::StorageEditor>,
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
        let cover_jobs = catalog.cover_paths(base);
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
            settings_tab: 0,
            stat_range: 1,
            stat_date,
            stat_game: None,
            stat_game_picker: PopoverState::default(),
            plugin_enabled: [true; 8],
            expanded_plugin: None,
            dialog: Default::default(),
            modal: Default::default(),
            cover_updates,
            cover_tx: Some(cover_tx),
            cover_jobs,
            backend: None,
            tray: None,
            archives: None,
            status: None,
            confirm_archive: None,
            rename_archive: None,
            steam_games: None,
            storage_editor: None,
            file_effects: Default::default(),
            picker: None,
            cover_request: 0,
            pending_launch: Default::default(),
        }
    }
    pub fn connect(&mut self, backend: Backend) {
        for game in &self.catalog.games {
            if let Some(url) = game.image_url.as_deref()
                && (url.starts_with("https://") || url.starts_with("http://"))
                && !self
                    .cover_jobs
                    .iter()
                    .find(|(id, _)| *id == game.id)
                    .is_some_and(|(_, paths)| paths.iter().any(|path| path.is_file()))
            {
                backend.cover(game);
            }
        }
        self.storage_editor = Some(storage::StorageEditor::new(
            galgame_core::db::CONFIG.lock().settings.storage.clone(),
        ));
        self.backend = Some(backend);
        self.load_plugin_state();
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
                self.load_plugin_state();
            },
            Err(error) => self.status = Some(error.to_string()),
        }
    }
}

fn sidebar_width(width: f32) -> f32 {
    if width < 768. { 60. } else { 122. }
}

fn tr(chinese: bool, zh: &'static str, en: &'static str) -> &'static str {
    if chinese { zh } else { en }
}

impl HostView for Manager {
    fn theme(&self) -> Theme {
        if self.dark {
            Theme {
                foreground: 0xe5e7eb,
                surface: 0x1e293b,
                panel: 0x334155,
                control: 0x253448,
                border: 0x415166,
                muted: 0x94a3b8,
                accent: 0x2563eb,
                on_accent: 0xffffff,
                selection: 0x334e70,
                control_hover: 0x384960,
                ..Theme::dark()
            }
        } else {
            Theme {
                surface: 0xffffff,
                control: 0xf1f5f9,
                border: 0xe2e8f0,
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
        std::thread::spawn(move || {
            for (id, paths) in jobs {
                if let Some(asset) = catalog::read_cover(&paths) {
                    if tx.send(CoverUpdate(id, asset)).is_err() {
                        break;
                    }
                    wake();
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
        let mut changed = false;
        for CoverUpdate(id, asset) in self.cover_updates.try_iter() {
            if let Some(game) = self.catalog.games.iter_mut().find(|game| game.id == id) {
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
                Message::Status(text) => self.status = Some(text),
                Message::Steam(games) => self.steam_games = Some(games),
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
        row(cx).width_percent(100.).height_percent(100.).background(Color::Surface) + |cx| {
            column(cx).width(sidebar_width).height_percent(100.).padding(12.).gap(8.).background(sidebar_bg)
                .border_right(1., Color::Border) + |cx|
            {
                self.sidebar(cx, compact);
            };
            column(cx).width(0.).grow(1.).height_percent(100.).min_width(0.).clip(true) + |cx| {
                column(cx).width_percent(100.).height(0.).grow(1.).min_height(0.).clip(true)
                    + |cx| match self.page {
                        Page::Games => self.games(cx),
                        Page::Plugins => self.plugins(cx),
                        Page::Statistics => self.statistics(cx),
                        Page::Settings => self.settings(cx),
                    };
                if let Some(status) = self.status.clone() {
                    row(cx).width_percent(100.).height(32.).padding_x(12.).gap(8.).align(Align::Center)
                        .background(Color::Panel).border_top(1., Color::Border) + |cx|
                    {
                        text(cx, status).width(0.).grow(1.).font_size(12).ellipsis(true);
                        if button(cx).text(tr(self.chinese, "关闭", "Dismiss")).clicked() {
                            self.status = None;
                        }
                    };
                }
            };
        };
        self.show_dialog(cx);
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
        for (page, asset, label) in entries {
            cx.keyed(page as u64, |cx| {
                let active = self.page == page;
                let clicked = button(cx).width_percent(100.).height(42.).radius(8.)
                    .background(if active { Color::Selection } else { Color::Surface })
                    .background_alpha(if active { 1. } else { 0. }).border(0., Color::Border).aria_label(label)
                    .children(|cx| {
                    row(cx).align(Align::Center).gap(8.) + |cx| {
                        icon(cx, asset).size(18., 18.).color(if active { Color::Info } else { Color::Muted });
                        if !compact {
                            text(cx, label).font_size(14).color(if active {
                                Color::Info
                            } else {
                                Color::Muted
                            });
                        }
                    };
                }).response.clicked();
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
