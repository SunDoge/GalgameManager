mod dialogs;
mod library;
mod pages;

use crate::{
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
    plugin_enabled: [bool; 8],
    expanded_plugin: Option<usize>,
    dialog: dialogs::Dialog,
    modal: ModalState,
    cover_updates: mpsc::Receiver<CoverUpdate>,
    cover_tx: Option<mpsc::Sender<CoverUpdate>>,
    cover_jobs: Vec<(u32, Vec<std::path::PathBuf>)>,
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
            plugin_enabled: [true; 8],
            expanded_plugin: None,
            dialog: Default::default(),
            modal: Default::default(),
            cover_updates,
            cover_tx: Some(cover_tx),
            cover_jobs,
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

    fn set_wake_callback(&mut self, wake: WakeCallback) {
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
        let mut changed = false;
        for CoverUpdate(id, asset) in self.cover_updates.try_iter() {
            if let Some(game) = self.catalog.games.iter_mut().find(|game| game.id == id) {
                game.cover = Some(asset);
                changed = true;
            }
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
            column(cx).width(0.).grow(1.).height_percent(100.).min_width(0.).clip(true)
                + |cx| match self.page {
                    Page::Games => self.games(cx),
                    Page::Plugins => self.plugins(cx),
                    Page::Statistics => self.statistics(cx),
                    Page::Settings => self.settings(cx),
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
