use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
};

use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime, TimeZone, Utc};

use super::{
    plugin_editor::{self, PluginDraft, PluginKind},
    *,
};

#[derive(Default)]
pub(super) enum Dialog {
    #[default]
    None,
    Edit(Edit),
    Saves(u32),
    RemoveGame(u32),
    DailyStats(DailyStats),
    ClearDailyStats,
    ForceSync {
        upload: bool,
    },

    Steam {
        query: String,
    },
}

#[derive(Default)]
pub(super) struct Edit {
    id: Option<u32>,
    name: String,
    exe: String,
    image: String,
    save_paths: Vec<String>,
    plugins: Vec<PluginDraft>,
    original_plugins: Vec<galgame_core::plugin::PluginInstance>,
    expanded_plugin: Option<usize>,
    added_time: String,
    last_played_time: String,
    initial_added_time: String,
    initial_last_played_time: String,
    playtime_minutes: u32,
    initial_minutes: u32,
    pending_cover: Option<(u64, String, String)>,
}

pub(super) struct DailyStats {
    id: u32,
    original: BTreeMap<NaiveDate, u32>,
    entries: BTreeMap<NaiveDate, u32>,
    new_date: String,
    date_picker: PopoverState,
    reveal: Option<NaiveDate>,
}

impl DailyStats {
    fn changes(&self) -> BTreeMap<NaiveDate, u32> {
        let mut changes = BTreeMap::new();
        for (&date, &seconds) in &self.entries {
            if seconds != self.original.get(&date).copied().unwrap_or_default() {
                changes.insert(date, seconds);
            }
        }
        for &date in self.original.keys() {
            if !self.entries.contains_key(&date) {
                changes.insert(date, 0);
            }
        }
        changes
    }
}

pub(super) struct RenameArchive {
    local: bool,
    old: String,
    name: String,
}

#[derive(Clone, Copy)]
pub(super) enum Picker {
    Cover,
    Executable,
    SaveDirectory,
    SaveFile,
}

enum ArchiveAction {
    Run(SaveAction),
    Rename { local: bool, name: String },
}

impl Manager {
    pub(super) fn open_editor(&mut self, id: Option<u32>) {
        let game = id.and_then(|id| self.catalog.games.iter().find(|game| game.id == id));
        let initial_minutes = game.map_or(0, |game| {
            u32::try_from(game.use_time.0.max(0) / 60).unwrap_or(u32::MAX)
        });
        let plugins = if self.backend.is_some() {
            let config = galgame_core::db::CONFIG.lock();
            if let Some(id) = id {
                config
                    .get_game_by_id(id)
                    .map(|game| game.plugins.clone())
                    .unwrap_or_default()
            } else {
                config.plugin_metadatas.defaults_for_new_game()
            }
        } else {
            Vec::new()
        };
        let added_time = game
            .and_then(|g| g.added_time)
            .map(format_edit_date)
            .unwrap_or_default();
        let last_played_time = game
            .and_then(|g| g.last_played_time.as_deref())
            .and_then(|date| date.parse::<DateTime<Utc>>().ok())
            .map(format_edit_date)
            .unwrap_or_default();
        self.status = None;
        self.dialog = Dialog::Edit(Edit {
            id,
            name: game.map(|g| g.name.clone()).unwrap_or_default(),
            exe: game
                .and_then(|g| g.excutable_path.clone())
                .unwrap_or_default(),
            image: game.and_then(|g| g.image_url.clone()).unwrap_or_default(),
            save_paths: game.map(|g| g.save_paths.clone()).unwrap_or_default(),
            original_plugins: plugins.clone(),
            plugins: plugins.into_iter().map(PluginDraft::new).collect(),
            expanded_plugin: None,
            initial_added_time: added_time.clone(),
            initial_last_played_time: last_played_time.clone(),
            added_time,
            last_played_time,
            playtime_minutes: initial_minutes,
            initial_minutes,
            pending_cover: None,
        });
        self.modal.open();
    }

    pub(super) fn apply_cover_search(&mut self, id: u64, result: Result<Option<String>, String>) {
        if !self.modal.is_open() {
            return;
        }
        let Dialog::Edit(edit) = &mut self.dialog else {
            return;
        };
        if !edit
            .pending_cover
            .as_ref()
            .is_some_and(|request| request.0 == id)
        {
            return;
        }
        if let Some((_, name, cover)) = edit.pending_cover.take()
            && name == edit.name
            && cover == edit.image
        {
            match result {
                Ok(Some(url)) => edit.image = url,
                Ok(None) => {
                    self.status =
                        Some(tr(self.chinese, "VNDB 未找到封面", "No cover found on VNDB").into())
                },
                Err(error) => self.status = Some(error),
            }
        }
    }

    pub(super) fn open_daily_stats(&mut self, id: u32, date: NaiveDate) {
        let original: BTreeMap<_, _> = self
            .catalog
            .games
            .iter()
            .find(|game| game.id == id)
            .into_iter()
            .flat_map(|game| &game.daily_playtime)
            .filter_map(|(date, &seconds)| Some((date.parse::<NaiveDate>().ok()?, seconds)))
            .collect();
        let entries = original.clone();
        let reveal = entries.contains_key(&date).then_some(date);
        self.status = None;
        self.dialog = Dialog::DailyStats(DailyStats {
            id,
            original,
            entries,
            new_date: self.catalog.settings.launch.logical_today().to_string(),
            date_picker: PopoverState::default(),
            reveal,
        });
        self.modal.open();
    }

    pub(super) fn open_saves(&mut self, id: u32, action: SaveAction) {
        self.dialog = Dialog::Saves(id);
        self.archives = None;
        self.confirm_archive = None;
        self.rename_archive = None;
        self.modal.open();
        if let Some(backend) = &self.backend {
            backend.save_action(id, action);
        }
    }

    pub(super) fn open_steam(&mut self) {
        if let Some(backend) = &self.backend {
            self.steam_games = None;
            self.status = None;
            self.dialog = Dialog::Steam {
                query: String::new(),
            };
            self.modal.open();
            backend.list_steam();
        }
    }

    fn pick_path(&mut self, picker: Picker) {
        use plico_platform::effect::{DialogFilter, EffectPayload, OpenDialogRequest};
        if self.picker.is_some() {
            return;
        }
        let effect = match picker {
            Picker::Cover => EffectPayload::DialogOpen(OpenDialogRequest {
                filters: vec![DialogFilter {
                    name: tr(self.chinese, "封面图片", "Cover images").into(),
                    extensions: ["png", "jpg", "jpeg", "webp", "gif"]
                        .map(str::to_owned)
                        .to_vec(),
                }],
                ..Default::default()
            }),
            Picker::Executable | Picker::SaveFile => EffectPayload::DialogOpen(Default::default()),
            Picker::SaveDirectory => EffectPayload::DialogPickDirectory(Default::default()),
        };
        self.picker = Some((self.file_effects.push(effect), picker));
    }

    pub(super) fn apply_picker(
        &mut self,
        picker: Picker,
        result: plico_platform::effect::EffectResult,
    ) -> bool {
        use plico_platform::effect::EffectResult;
        match result {
            EffectResult::DialogPaths(Some(paths))
                if let Dialog::Edit(edit) = &mut self.dialog
                    && self.modal.is_open()
                    && let Some(path) = paths.first().cloned() =>
            {
                match picker {
                    Picker::Cover => edit.image = path,
                    Picker::Executable => edit.exe = path,
                    Picker::SaveDirectory | Picker::SaveFile => {
                        if !edit.save_paths.contains(&path) {
                            edit.save_paths.push(path);
                        }
                    },
                }
                true
            },
            EffectResult::Error { message, .. } => {
                self.status = Some(message);
                true
            },
            _ => false,
        }
    }

    #[component]
    #[rustfmt::skip]
    pub(super) fn show_dialog(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let mut close = false;
        let mut save = false;
        let mut archive_action = None;
        let mut delete_game = None;
        let mut picker_request = None;
        let connected = self.backend.is_some();
        let width = (cx.viewport_width() - 32.).clamp(240., 620.);
        match &mut self.dialog {
            Dialog::None => {},
            Dialog::Edit(edit) => {
                let title = edit.id.map(|id| format!("{} (ID = {id})", tr(zh, "编辑游戏", "Edit game")))
                    .unwrap_or_else(|| tr(zh, "添加游戏", "Add game").into());
                let game = edit.id.and_then(|id| self.catalog.games.iter().find(|game| game.id == id));
                let body_height = (cx.viewport_size()[1] - 200.).max(110.);
                modal(cx, &mut self.modal).width(width).title(title) + |cx| {
                    column(cx).width_percent(100.).gap(14.) + |cx| {
                        scroll(cx).width_percent(100.).max_height(body_height).padding_right(12.).gap(14.) + |cx| {
                            row(cx).width_percent(100.).align(Align::Start).gap(16.) + |cx| {
                                if width >= 450. {
                                    column(cx).width(132.).radius(8.).clip(true) + |cx| {
                                        if let Some(game) = game {
                                            library::cover(cx, game, &mut self.cover_cache, 132., 192.);
                                        } else {
                                            library::cover(cx, &Game::default(), &mut self.cover_cache, 132., 192.);
                                        }
                                    };
                                }
                                column(cx).width(0.).grow(1.).gap(10.) + |cx| {
                                    field(cx, tr(zh, "游戏名称", "Game name"), &mut edit.name);
                                    if path_field(cx, tr(zh, "封面图片", "Cover image"), &mut edit.image) {
                                        picker_request = Some(Picker::Cover);
                                    }
                                    if let Some(backend) = &self.backend
                                        && icon_text_button(
                                            cx,
                                            &icons::SEARCH,
                                            if edit.pending_cover.is_some() {
                                                tr(zh, "取消查找封面", "Cancel cover search")
                                            } else {
                                                tr(zh, "从 VNDB 查找封面", "Find cover on VNDB")
                                            },
                                            ButtonTone::Default,
                                            edit.name.trim().is_empty() && edit.pending_cover.is_none(),
                                        )
                                        && edit.pending_cover.take().is_none()
                                    {
                                        self.cover_request = self.cover_request.wrapping_add(1);
                                        let id = self.cover_request;
                                        edit.pending_cover =
                                            Some((id, edit.name.clone(), edit.image.clone()));
                                        backend.search_cover(id, edit.name.clone());
                                    }
                                    if path_field(cx, tr(zh, "启动路径", "Executable"), &mut edit.exe) {
                                        picker_request = Some(Picker::Executable);
                                    }
                                    let label = tr(zh, "存档路径", "Save paths");
                                    row(cx).width_percent(100.).align(Align::Center).gap(6.) + |cx| {
                                        text(cx, label).width(0.).grow(1.).font_size(12).weight(600);
                                        if dialog_icon_button(cx, &icons::FILE_ARCHIVE, tr(zh, "添加文件", "Add file"), Color::Info) {
                                            picker_request = Some(Picker::SaveFile);
                                        }
                                        if dialog_icon_button(cx, &icons::FOLDER_PLUS, tr(zh, "添加目录", "Add folder"), Color::Info) {
                                            picker_request = Some(Picker::SaveDirectory);
                                        }
                                        if dialog_icon_button(cx, &icons::CIRCLE_PLUS, tr(zh, "手动添加路径", "Enter path"), Color::Info) {
                                            edit.save_paths.push(String::new());
                                        }
                                    };
                                    let mut remove = None;
                                    if !edit.save_paths.is_empty() {
                                        let height = (edit.save_paths.len() as f32 * 38.).min(112.);
                                        scroll(cx).width_percent(100.).height(height).gap(4.) + |cx| {
                                            for (index, path) in edit.save_paths.iter_mut().enumerate() {
                                                cx.keyed(index as u64, |cx| {
                                                    row(cx).width_percent(100.).align(Align::Center).gap(6.) + |cx| {
                                                        text_input_string(cx, label, path)
                                                            .width(0.).grow(1.).height(CONTROL_H).placeholder(label);
                                                        if dialog_icon_button(cx, &icons::TRASH, tr(zh, "移除路径", "Remove path"), Color::Danger) {
                                                            remove = Some(index);
                                                        }
                                                    };
                                                });
                                            }
                                        };
                                    }
                                    if let Some(index) = remove {
                                        edit.save_paths.remove(index);
                                    }
                                };
                            };
                            if edit.id.is_some() {
                                row(cx).width_percent(100.).gap(10.) + |cx| {
                                    column(cx).width(0.).grow(1.) + |cx| {
                                        date_field(cx, zh, tr(zh, "添加时间", "Date added"), tr(zh, "选择添加日期", "Choose date added"), &mut edit.added_time);
                                    };
                                    column(cx).width(0.).grow(1.) + |cx| {
                                        date_field(cx, zh, tr(zh, "最后游玩时间", "Last played"), tr(zh, "选择最后游玩日期", "Choose last played date"), &mut edit.last_played_time);
                                    };
                                };
                                text(cx, tr(zh, "总游玩时长", "Total playtime")).font_size(12).weight(600);
                                duration_fields(cx, zh, &mut edit.playtime_minutes, u32::MAX);
                                text(cx, tr(zh, "每日记录可在统计页单独编辑。", "Daily records can be edited from Statistics."))
                                    .width_percent(100.).font_size(11).color(Color::Muted);
                            }
                            if connected {
                                game_plugins(cx, &mut edit.plugins, &mut edit.expanded_plugin, zh, self.dark);
                            }
                        };
                        if let Some(status) = self.status.as_ref() {
                            text(cx, status).width_percent(100.).font_size(12).color(Color::Danger);
                        }
                        row(cx)
                            .width_percent(100.)
                            .padding_top(10.)
                            .border_top(1., subtle_border(self.dark))
                            .align(Align::Center)
                            .gap(8.)
                            + |cx| {
                                if let Some(id) = edit.id
                                    && let Some(backend) = &self.backend
                                    && tooltip(cx, tr(zh, "打开游戏目录", "Open game directory"))
                                        .children(|cx| {
                                            button(cx)
                                                .aria_label(tr(zh, "打开目录", "Open game directory"))
                                                .width(CONTROL_H)
                                                .height(CONTROL_H)
                                                .padding(0.)
                                                .children(|cx| {
                                                    icon(cx, &icons::FOLDER).size(15., 15.);
                                                })
                                                .response
                                                .clicked()
                                        })
                                        .inner
                                {
                                    backend.open_game_folder(id);
                                }
                                if connected
                                    && let Some(id) = edit.id
                                    && icon_text_button(
                                        cx,
                                        &icons::TRASH,
                                        tr(zh, "移除条目", "Remove"),
                                        ButtonTone::Danger,
                                        false,
                                    )
                                {
                                    delete_game = Some(id);
                                }
                                column(cx).grow(1.).end();
                                close |= plain_button(cx, tr(zh, "取消", "Cancel"), false);
                                save |= icon_text_button(
                                    cx,
                                    &icons::SAVE,
                                    tr(zh, "保存更改", "Save changes"),
                                    ButtonTone::Primary,
                                    edit.name.trim().is_empty(),
                                );
                            };
                    };
                };
            },
            Dialog::Saves(id) => {
                let id = *id;
                let dark = self.dark;
                let merged = self.archives.as_ref().map(|(_, local, remote)| merge_archives(local, remote));
                modal(cx, &mut self.modal).width(width).title(tr(zh, "存档管理", "Manage saves")) + |cx| {
                    column(cx).width_percent(100.).min_height(240.).gap(12.) + |cx| {
                        row(cx)
                            .width_percent(100.)
                            .padding_bottom(10.)
                            .border_bottom(1., subtle_border(dark))
                            .align(Align::Center)
                            .gap(8.)
                            + |cx| {
                                if let Some(game) =
                                    self.catalog.games.iter().find(|game| game.id == id)
                                {
                                    text(cx, &game.name).width(0.).grow(1.).font_size(15).weight(700)
                                        .ellipsis(true);
                                }
                                if let Some(merged) = &merged {
                                    let count = if zh { format!("{} 个存档", merged.len()) } else { format!("{} backups", merged.len()) };
                                    badge_colored(cx, &count, Color::Control, Color::Muted);
                                }
                                if icon_text_button(
                                    cx,
                                    &icons::ARCHIVE,
                                    tr(zh, "创建备份", "Back up"),
                                    ButtonTone::Primary,
                                    !connected,
                                ) {
                                    archive_action =
                                        Some((id, ArchiveAction::Run(SaveAction::Backup)));
                                }
                                if icon_text_button(
                                    cx,
                                    &icons::REFRESH_CW,
                                    tr(zh, "刷新", "Refresh"),
                                    ButtonTone::Default,
                                    !connected,
                                ) {
                                    archive_action =
                                        Some((id, ArchiveAction::Run(SaveAction::List)));
                                }
                            };
                        if let Some(merged) = &merged {
                            let has_remote =
                                self.catalog.settings.storage.provider.selection() != 0;
                            if merged.is_empty() {
                                column(cx).width_percent(100.).padding_y(40.).align(Align::Center) + |cx| {
                                    text(cx, tr(zh, "没有存档备份", "No backups yet"))
                                        .font_size(13).color(Color::Muted);
                                };
                            } else {
                                let list_height = (merged.len() as f32 * 54.)
                                    .min((cx.viewport_size()[1] * 0.55).clamp(200., 560.));
                                virtual_list(cx, merged.len(), 54.)
                                    .width_percent(100.)
                                    .height(list_height)
                                    .rows(
                                        |index| {
                                            let mut hasher = DefaultHasher::new();
                                            merged[index].name.hash(&mut hasher);
                                            hasher.finish()
                                        },
                                        |cx, index| {
                                            if let Some(action) = archive_row(cx, &merged[index], zh, dark, has_remote) {
                                                archive_action = Some((id, action));
                                            }
                                        },
                                    );
                            }
                        } else {
                            column(cx)
                                .width_percent(100.)
                                .padding_y(40.)
                                .align(Align::Center)
                                + |cx| {
                                    text(
                                        cx,
                                        if connected {
                                            tr(zh, "正在读取存档…", "Loading backups…")
                                        } else {
                                            tr(zh, "存档服务未连接", "Archives are unavailable")
                                        },
                                    )
                                    .font_size(13)
                                    .color(Color::Muted);
                                };
                        }
                        if let Some(rename) = &mut self.rename_archive {
                            let mut apply = false;
                            let mut cancel = false;
                            row(cx)
                                .width_percent(100.)
                                .padding(8.)
                                .radius(8.)
                                .background(subtle_surface(dark))
                                .border(1., subtle_border(dark))
                                .align(Align::Center)
                                .gap(6.)
                                + |cx| {
                                    text_input_string(cx, tr(zh, "新文件名", "New filename"), &mut rename.name)
                                        .width(0.)
                                        .grow(1.)
                                        .height(CONTROL_H);
                                    cancel = plain_button(cx, tr(zh, "取消", "Cancel"), false);
                                    apply = icon_text_button(
                                        cx,
                                        &icons::SAVE,
                                        tr(zh, "保存名称", "Save"),
                                        ButtonTone::Primary,
                                        rename.name.trim().is_empty(),
                                    );
                                };
                            if apply && let Some(backend) = &self.backend {
                                let action = if rename.local {
                                    SaveAction::RenameLocal(rename.old.clone(), rename.name.trim().into())
                                } else {
                                    SaveAction::RenameRemote(rename.old.clone(), rename.name.trim().into())
                                };
                                backend.save_action(id, action);
                            }
                            if apply || cancel {
                                self.rename_archive = None;
                            }
                        }
                        if let Some(action) = &self.confirm_archive {
                            let (label, filename) = match action {
                                SaveAction::Restore(name) => (tr(zh, "用此备份覆盖当前存档？", "Replace current saves with this backup?"), name.as_str()),
                                SaveAction::DeleteLocal(name) => (tr(zh, "删除此本地备份？", "Delete this local backup?"), name.as_str()),
                                SaveAction::DeleteRemote(name) => (tr(zh, "删除此远端备份？", "Delete this remote backup?"), name.as_str()),
                                _ => (tr(zh, "确认操作？", "Confirm this action?"), ""),
                            };
                            let question = format!("{label} {filename}");
                            row(cx)
                                .width_percent(100.)
                                .padding(10.)
                                .radius(8.)
                                .background(Color::Literal(if dark { 0x451a03 } else { 0xfef3c7 }))
                                .border(1., Color::Warning)
                                .align(Align::Center)
                                .gap(8.)
                                + |cx| {
                                    icon(cx, &icons::TRIANGLE_ALERT)
                                        .size(16., 16.)
                                        .color(Color::Warning);
                                    text(cx, question)
                                    .width(0.)
                                    .grow(1.)
                                    .font_size(12);
                                    if plain_button(cx, tr(zh, "取消", "Cancel"), false) {
                                        self.confirm_archive = None;
                                    }
                                    if button(cx)
                                        .text(tr(zh, "确认操作", "Confirm"))
                                        .height(CONTROL_H)
                                        .padding_y(0.)
                                        .color(Color::Danger)
                                        .clicked()
                                        && let Some(action) = self.confirm_archive.take()
                                        && let Some(backend) = &self.backend
                                    {
                                        backend.save_action(id, action);
                                    }
                                };
                        }
                    };
                };
            },
            Dialog::Steam { query } => {
                let list_height = (cx.viewport_size()[1] * 0.60).clamp(240., 580.);
                modal(cx, &mut self.modal).width(width).title(tr(zh, "导入 Steam 游戏", "Import Steam games")) + |cx| {
                    column(cx).width_percent(100.).gap(10.) + |cx| {
                        match &self.steam_games {
                            None => { text(cx, tr(zh, "扫描中…", "Scanning library…")); },
                            Some(games) if games.is_empty() => {
                                text(cx, tr(zh, "没有可导入的游戏", "No games available to import"));
                            },
                            Some(games) => {
                                let label = tr(zh, "搜索 Steam 游戏", "Search Steam games");
                                let changed = text_input_string(cx, label, query).width_percent(100.)
                                    .height(CONTROL_H).placeholder(label).response().changed();
                                let needle = query.trim().to_lowercase();
                                let filtered: Vec<_> = games.iter()
                                    .filter(|game| game.name.to_lowercase().contains(&needle))
                                    .collect();
                                let count = if needle.is_empty() { games.len().to_string() } else { format!("{} / {}", filtered.len(), games.len()) };
                                text(cx, format!("{count} {}", tr(zh, "款游戏", "games"))).font_size(12).color(Color::Muted);
                                if filtered.is_empty() {
                                    text(cx, tr(zh, "没有匹配的游戏", "No matching games")).color(Color::Muted);
                                } else {
                                    virtual_list(cx, filtered.len(), 78.)
                                        .width_percent(100.).height((filtered.len() as f32 * 78.).min(list_height)).reveal(changed.then_some(0))
                                        .rows(|index| u64::from(filtered[index].appid), |cx, index| {
                                            let game = filtered[index];
                                            row(cx).width_percent(100.).height(72.).gap(12.).align(Align::Center) + |cx| {
                                                column(cx).width(44.).height(66.).radius(5.).clip(true).shrink(0.) + |cx| {
                                                    if cx.in_view(0., [0.; 4]) {
                                                        let cover = self.steam_covers
                                                            .entry(game.appid)
                                                            .or_insert_with(|| {
                                                                if let Some(backend) = &self.backend {
                                                                    backend.steam_cover(game);
                                                                }
                                                                None
                                                            });
                                                        library::cover_picture(
                                                            cx, cover.as_ref(), &game.name, &mut self.cover_cache, 44., 66.,
                                                        );
                                                    }
                                                };
                                                column(cx).width(0.).grow(1.).gap(4.) + |cx| {
                                                    text(cx, &game.name).width_percent(100.).ellipsis(true);
                                                    text(cx, game.size_on_disk.map_or_else(|| format!("#{}", game.appid), format_bytes))
                                                        .font_size(11).color(Color::Muted);
                                                };
                                                if button(cx).text(tr(zh, "导入", "Import")).clicked()
                                                    && let Some(backend) = &self.backend
                                                {
                                                    match backend.import_steam(game.clone()) {
                                                        Ok(()) => close = true,
                                                        Err(error) => self.status = Some(error.to_string()),
                                                    }
                                                }
                                            };
                                        });
                                }
                            },
                        }
                        if let Some(status) = self.status.as_deref() {
                            text(cx, status).font_size(12).color(Color::Muted);
                        }
                    };
                };
            },
            Dialog::DailyStats(draft) => {
                let height = (cx.viewport_size()[1] - 255.).clamp(80., 420.);
                let compact = width < 500.;
                let row_height = if compact { 72. } else { 44. };
                let game = self.catalog.games.iter().find(|game| game.id == draft.id);
                let today = self.catalog.settings.launch.logical_today();
                let panel = card_surface(self.dark);
                let glass = plico::LiquidGlass {
                    tint: panel,
                    tint_opacity: 0.82,
                    fallback: panel,
                    refraction: 0.,
                    rim: 0.25,
                    bevel: 14.,
                    ..Default::default()
                };
                modal(cx, &mut self.modal).width(width).title(tr(zh, "编辑每日时长", "Edit daily playtime")).material(glass) + |cx| {
                    column(cx).width_percent(100.).gap(12.) + |cx| {
                        if let Some(game) = game {
                            row(cx).width_percent(100.).align(Align::Center).gap(10.) + |cx| {
                                column(cx).width(30.).height(40.).radius(4.).clip(true) + |cx| {
                                    library::cover(cx, game, &mut self.cover_cache, 30., 40.);
                                };
                                text(cx, &game.name).width(0.).grow(1.).ellipsis(true).weight(600);
                            };
                        }
                        row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
                            let label = tr(zh, "日期（YYYY-MM-DD）", "Date (YYYY-MM-DD)");
                            text_input_string(cx, label, &mut draft.new_date)
                                .width(0.).grow(1.).height(CONTROL_H).placeholder(label);
                            let date = draft.new_date.trim().parse::<NaiveDate>().ok();
                            if let Some(mut date) = date.and_then(calendar_date).or_else(|| calendar_date(today))
                                && plico::widgets::date_picker_button(cx, tr(zh, "选择日期", "Choose date"), tr(zh, "日历", "Calendar"), &mut date, &mut draft.date_picker)
                                && let Some(date) = from_calendar(date)
                            {
                                draft.new_date = date.to_string();
                            }
                            let date = draft.new_date.trim().parse::<NaiveDate>().ok().filter(|date| *date <= today);
                            if plain_button(cx, tr(zh, "添加日期", "Add date"), date.is_none())
                                && let Some(date) = date
                            {
                                draft.entries.entry(date).or_default();
                                draft.reveal = Some(date);
                            }
                        };
                        let count = draft.entries.len();
                        let reveal = draft.reveal.take().and_then(|date| {
                            draft.entries.keys().rev().position(|entry| *entry == date)
                        });
                        let mut remove = None;
                        let dates: Vec<_> = draft.entries.keys().rev().copied().collect();
                        let list_height = (count as f32 * row_height).min(height).max(1.);
                        virtual_list(cx, count, row_height).width_percent(100.).height(list_height)
                            .reveal(reveal)
                            .rows(|index| dates[index].num_days_from_ce() as u64, |cx, index| {
                                let date = dates[index];
                                let seconds = draft.entries.get_mut(&date).expect("date from draft");
                                let mut minutes = *seconds / 60;
                                if daily_record_row(cx, zh, date, &mut minutes, row_height, compact) {
                                    remove = Some(date);
                                }
                                *seconds = minutes.saturating_mul(60).saturating_add(*seconds % 60);
                            });
                        if let Some(date) = remove {
                            draft.entries.remove(&date);
                        }
                        if draft.entries.is_empty() {
                            text(cx, tr(zh, "没有每日记录", "No daily records")).font_size(12).color(Color::Muted);
                        }
                        let total: i64 = draft.entries.values().copied().map(i64::from).sum();
                        let original_total: i64 = draft.original.values().copied().map(i64::from).sum();
                        let delta = total - original_total;
                        let summary = if delta == 0 {
                            format!("{} {}", tr(zh, "记录总时长", "Recorded playtime"), catalog::duration(total))
                        } else {
                            format!("{} {} ({}{})", tr(zh, "记录总时长", "Recorded playtime"), catalog::duration(total),
                                if delta > 0 { "+" } else { "−" }, catalog::duration(delta.abs()))
                        };
                        text(cx, summary).font_size(12).color(Color::Muted);
                        if let Some(status) = self.status.as_deref() {
                            text(cx, status).font_size(12).color(Color::Danger);
                        }
                        row(cx)
                            .width_percent(100.)
                            .padding_top(10.)
                            .border_top(1., subtle_border(self.dark))
                            .gap(8.)
                            .justify(Justify::End)
                            + |cx| {
                                close |= plain_button(cx, tr(zh, "取消", "Cancel"), false);
                                if icon_text_button(cx, &icons::SAVE, tr(zh, "保存", "Save"), ButtonTone::Primary, !connected)
                                    && let Some(backend) = &self.backend
                                {
                                    match galgame_core::bindings::set_daily_playtimes(&backend.host, draft.id, draft.changes()) {
                                        Ok(()) => close = true,
                                        Err(error) => self.status = Some(error.to_string()),
                                    }
                                }
                            };
                    };
                };
            },
            Dialog::ClearDailyStats => {
                modal(cx, &mut self.modal).width(width).title(tr(zh, "清除每日统计", "Clear daily statistics")) + |cx| {
                    column(cx).width_percent(100.).gap(14.) + |cx| {
                        row(cx).width_percent(100.).align(Align::Center).gap(10.) + |cx| {
                            icon(cx, &icons::TRIANGLE_ALERT).size(18., 18.).color(Color::Warning);
                            text(
                                cx,
                                tr(zh, "清除所有游戏的每日记录？累计时长会保留。",
                                    "Clear daily entries for all games? All-time totals will be kept."),
                            ).width(0.).grow(1.).font_size(13);
                        };
                        row(cx).width_percent(100.).gap(8.).justify(Justify::End) + |cx| {
                            close |= plain_button(cx, tr(zh, "取消", "Cancel"), false);
                            if icon_text_button(
                                cx,
                                &icons::TRASH,
                                tr(zh, "确认清除", "Clear entries"),
                                ButtonTone::Danger,
                                false,
                            )
                                && let Some(backend) = &self.backend
                            {
                                match galgame_core::bindings::clear_all_daily_playtime(backend.host.clone()) {
                                    Ok(()) => close = true,
                                    Err(error) => self.status = Some(error.to_string()),
                                }
                            }
                        };
                    };
                };
            },
            Dialog::ForceSync { upload } => {
                let upload = *upload;
                modal(cx, &mut self.modal).width(width).title(tr(zh, "覆盖配置", "Overwrite configuration")) + |cx| {
                    column(cx).width_percent(100.).gap(14.) + |cx| {
                        let warning = if upload {
                            tr(zh, "用当前游戏库配置替换远端配置？", "Replace the remote configuration with the current library?")
                        } else {
                            tr(zh, "用远端配置替换当前游戏库配置？", "Replace the current library configuration with the remote copy?")
                        };
                        row(cx).width_percent(100.).align(Align::Center).gap(10.) + |cx| {
                            icon(cx, &icons::TRIANGLE_ALERT).size(18., 18.).color(Color::Warning);
                            text(cx, warning).width(0.).grow(1.).font_size(13);
                        };
                        row(cx).width_percent(100.).gap(8.).justify(Justify::End) + |cx| {
                            close |= plain_button(cx, tr(zh, "取消", "Cancel"), false);
                            if icon_text_button(
                                cx,
                                if upload { &icons::UPLOAD } else { &icons::DOWNLOAD },
                                tr(zh, "确认覆盖", "Confirm overwrite"),
                                ButtonTone::Danger,
                                false,
                            )
                                && let Some(backend) = &self.backend
                            {
                                backend.sync_config(upload, false);
                                close = true;
                            }
                        };
                    };
                };
            },
            Dialog::RemoveGame(id) => {
                let id = *id;
                modal(cx, &mut self.modal).width(width).title(tr(zh, "移除游戏条目", "Remove game entry")) + |cx| {
                    column(cx).width_percent(100.).gap(14.) + |cx| {
                        row(cx).width_percent(100.).align(Align::Center).gap(10.) + |cx| {
                            icon(cx, &icons::TRIANGLE_ALERT).size(18., 18.).color(Color::Warning);
                            text(
                                cx,
                                tr(zh, "游戏安装文件和存档备份会保留。", "Installed files and backups will be retained."),
                            ).width(0.).grow(1.).font_size(13);
                        };
                        row(cx).width_percent(100.).gap(8.).justify(Justify::End) + |cx| {
                            close |= plain_button(cx, tr(zh, "取消", "Cancel"), false);
                            if icon_text_button(
                                cx,
                                &icons::TRASH,
                                tr(zh, "确认移除", "Remove game"),
                                ButtonTone::Danger,
                                false,
                            )
                                && let Some(backend) = &self.backend
                            {
                                match backend.remove_game(id) {
                                    Ok(()) => close = true,
                                    Err(error) => self.status = Some(error.to_string()),
                                }
                            }
                        };
                    };
                };
            },
        }
        if let Some(id) = delete_game {
            self.dialog = Dialog::RemoveGame(id);
        }
        match archive_action {
            Some((
                _,
                ArchiveAction::Run(
                    action @ (SaveAction::Restore(_)
                    | SaveAction::DeleteLocal(_)
                    | SaveAction::DeleteRemote(_)),
                ),
            )) => self.confirm_archive = Some(action),
            Some((id, ArchiveAction::Run(action))) => {
                if let Some(backend) = &self.backend {
                    backend.save_action(id, action);
                }
            },
            Some((_, ArchiveAction::Rename { local, name })) => {
                self.rename_archive = Some(RenameArchive {
                    local,
                    old: name.clone(),
                    name,
                });
            },
            None => {},
        }
        if save && let Dialog::Edit(edit) = &self.dialog {
            if let Some(backend) = &self.backend {
                let result = self.backend_edit(backend, edit);
                match result {
                    Ok(()) => {
                        self.status = None;
                        close = true;
                    },
                    Err(error) => self.status = Some(error.to_string()),
                }
            } else if let Dialog::Edit(edit) = std::mem::take(&mut self.dialog) {
                self.save_preview(edit);
                close = true;
            }
        }
        if let Some(request) = picker_request {
            self.pick_path(request);
        }
        if close {
            self.picker = None;
            self.modal.close();
        }
    }

    fn backend_edit(&self, backend: &Backend, edit: &Edit) -> galgame_core::error::Result<()> {
        let plugins = edit
            .plugins
            .iter()
            .map(|draft| draft.finish(self.chinese))
            .collect::<galgame_core::error::Result<Vec<_>>>()?;
        let plugins = (serde_json::to_value(&plugins)?
            != serde_json::to_value(&edit.original_plugins)?)
        .then_some(plugins);
        let dates = edit.dates(self.chinese)?;
        backend.edit_game(galgame_core::bindings::GameEdit {
            id: edit.id,
            name: edit.name.trim().to_owned(),
            executable: nonempty(&edit.exe),
            cover: nonempty(&edit.image),
            save_paths: edit
                .save_paths
                .iter()
                .filter_map(|path| nonempty(path))
                .collect(),
            plugins,
            steam: None,
            dates,
            playtime_minutes: (edit.playtime_minutes != edit.initial_minutes)
                .then_some(edit.playtime_minutes),
        })?;
        Ok(())
    }

    fn save_preview(&mut self, edit: Edit) {
        let dates = edit.dates(self.chinese).unwrap_or_default();
        let mut game = edit
            .id
            .and_then(|id| self.catalog.games.iter().find(|game| game.id == id))
            .cloned()
            .unwrap_or_else(|| Game {
                id: self
                    .catalog
                    .games
                    .iter()
                    .map(|g| g.id)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1),
                ..Game::default()
            });
        game.name = edit.name.trim().into();
        if let Some(added) = dates.added {
            game.added_time = Some(added);
        }
        if let Some(last_played) = dates.last_played {
            game.last_played_time = last_played.map(|date| date.to_rfc3339());
        }
        if edit.playtime_minutes != edit.initial_minutes {
            game.use_time.0 =
                i64::from(edit.playtime_minutes) * 60 + game.use_time.0.rem_euclid(60);
        }
        game.excutable_path = (!edit.exe.trim().is_empty()).then_some(edit.exe);
        game.image_url = (!edit.image.trim().is_empty()).then_some(edit.image);
        game.save_paths = edit
            .save_paths
            .iter()
            .filter_map(|path| nonempty(path))
            .collect();
        self.library_order.invalidate();
        self.stat_period = None;
        if let Some(existing) = self.catalog.games.iter_mut().find(|g| g.id == game.id) {
            *existing = game;
        } else {
            self.catalog.games.push(game);
        }
    }
}

fn nonempty(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArchiveStatus {
    Synced,
    LocalOnly,
    RemoteOnly,
}

struct MergedArchive {
    name: String,
    size: u64,
    status: ArchiveStatus,
}

fn merge_archives(
    local: &[galgame_core::archive::ArchiveInfo],
    remote: &[galgame_core::archive::ArchiveInfo],
) -> Vec<MergedArchive> {
    let mut by_name: std::collections::BTreeMap<String, (Option<u64>, Option<u64>)> =
        std::collections::BTreeMap::new();
    for item in local {
        by_name.entry(item.name.clone()).or_default().0 = Some(item.size);
    }
    for item in remote {
        by_name.entry(item.name.clone()).or_default().1 = Some(item.size);
    }
    by_name
        .into_iter()
        .rev()
        .map(|(name, (local_size, remote_size))| {
            let status = match (local_size, remote_size) {
                (Some(_), Some(_)) => ArchiveStatus::Synced,
                (Some(_), None) => ArchiveStatus::LocalOnly,
                (None, Some(_)) => ArchiveStatus::RemoteOnly,
                (None, None) => unreachable!(),
            };
            MergedArchive {
                name,
                size: local_size.or(remote_size).unwrap_or(0),
                status,
            }
        })
        .collect()
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.;
    const MB: f64 = 1024. * 1024.;
    const GB: f64 = 1024. * 1024. * 1024.;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

#[component]
#[rustfmt::skip]
fn archive_row(
    cx: &mut UiContext,
    item: &MergedArchive,
    zh: bool,
    dark: bool,
    has_remote: bool,
) -> Option<ArchiveAction> {
    let mut action = None;
    let has_local = matches!(item.status, ArchiveStatus::Synced | ArchiveStatus::LocalOnly);
    let (badge_label, badge_bg, badge_fg) = match item.status {
        ArchiveStatus::Synced => (
            tr(zh, "本地和远端", "Local & remote"),
            Color::Literal(if dark { 0x064e3b } else { 0xd1fae5 }),
            Color::Literal(if dark { 0x34d399 } else { 0x047857 }),
        ),
        ArchiveStatus::LocalOnly => (
            tr(zh, "仅此配置库", "This profile only"),
            Color::Selection,
            Color::Info,
        ),
        ArchiveStatus::RemoteOnly => (
            tr(zh, "仅远端", "Remote"),
            Color::Literal(if dark { 0x451a03 } else { 0xfef3c7 }),
            Color::Literal(if dark { 0xfbbf24 } else { 0xb45309 }),
        ),
    };
    row(cx)
        .width_percent(100.)
        .height(48.)
        .align(Align::Center)
        .gap(8.)
        .padding_x(10.)
        .padding_y(6.)
        .background(subtle_surface(dark))
        .border(1., subtle_border(dark))
        .radius(8.)
        + |cx| {
            icon(cx, &icons::FILE_ARCHIVE)
                .size(16., 16.)
                .color(Color::Muted);
            column(cx).width(0.).grow(1.).gap(2.) + |cx| {
                row(cx).align(Align::Center).gap(6.) + |cx| {
                    text(cx, &item.name).width(0.).grow(1.).font_size(12).weight(550).ellipsis(true);
                    badge_colored(cx, badge_label, badge_bg, badge_fg);
                };
                text(cx, format_bytes(item.size))
                    .font_size(10)
                    .color(Color::Muted)
                    .tabular_nums(true);
            };
            if has_local {
                if dialog_icon_button(cx, &icons::UNDO_2, tr(zh, "恢复存档", "Restore"), Color::Info) {
                    action = Some(ArchiveAction::Run(SaveAction::Restore(item.name.clone())));
                }
                if has_remote
                    && item.status == ArchiveStatus::LocalOnly
                    && dialog_icon_button(cx, &icons::CLOUD_UPLOAD, tr(zh, "上传到远端", "Upload"), Color::Success)
                {
                    action = Some(ArchiveAction::Run(SaveAction::Upload(item.name.clone())));
                }
            } else if dialog_icon_button(cx, &icons::CLOUD_DOWNLOAD, tr(zh, "下载到本地", "Download"), Color::Info) {
                action = Some(ArchiveAction::Run(SaveAction::Download(item.name.clone())));
            }
            if dialog_icon_button(cx, &icons::PENCIL, tr(zh, "重命名", "Rename"), Color::Muted) {
                action = Some(ArchiveAction::Rename {
                    local: has_local,
                    name: item.name.clone(),
                });
            }
            if has_local && dialog_icon_button(cx, &icons::TRASH, tr(zh, "删除本地备份", "Delete local backup"), Color::Danger) {
                action = Some(ArchiveAction::Run(SaveAction::DeleteLocal(item.name.clone())));
            }
            if item.status != ArchiveStatus::LocalOnly
                && dialog_icon_button(cx, &icons::TRASH, tr(zh, "删除远端备份", "Delete remote backup"), Color::Danger)
            {
                action = Some(ArchiveAction::Run(SaveAction::DeleteRemote(item.name.clone())));
            }
        };
    action
}

#[component]
fn dialog_icon_button(cx: &mut UiContext, asset: &SvgAsset, label: &str, color: Color) -> bool {
    tooltip(cx, label)
        .children(|cx| {
            button(cx)
                .aria_label(label)
                .width(28.)
                .height(28.)
                .padding(0.)
                .children(|cx| {
                    icon(cx, asset).size(14., 14.).color(color);
                })
                .response
                .clicked()
        })
        .inner
}

#[component]
#[rustfmt::skip]
fn game_plugins(cx: &mut UiContext, plugins: &mut Vec<PluginDraft>, expanded: &mut Option<usize>, zh: bool, dark: bool) {
    let add_label = tr(zh, "添加插件", "Add a plugin");
    let mut selected = None;
    let mut options = vec![(None, add_label)];
    options.extend(PluginKind::ALL.iter().copied().filter(|kind| kind.available()).map(|kind| (Some(kind), kind.name(zh))));
    plugin_editor::choice(cx, add_label, &mut selected, &options);
    if let Some(kind) = selected {
        let config = galgame_core::db::CONFIG.lock();
        plugins.push(PluginDraft::new(kind.default_instance(&config.plugin_metadatas)));
        *expanded = Some(plugins.len() - 1);
    }
    if plugins.is_empty() {
        text(cx, tr(zh, "未添加任何插件", "No plugins added")).font_size(12).color(Color::Muted);
    }
    let mut remove = None;
    for (index, plugin) in plugins.iter_mut().enumerate() {
        cx.keyed(index as u64, |cx| {
            let open = *expanded == Some(index);
            let name = plugin.kind().name(zh);
            column(cx).width_percent(100.).padding(8.).gap(8.)
                .radius(8.).border(1., subtle_border(dark)) + |cx| {
                    row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
                        if button(cx).text(name).width(0.).grow(1.).height(CONTROL_H).clicked() {
                            *expanded = (!open).then_some(index);
                        }
                        if dialog_icon_button(cx, &icons::TRASH, tr(zh, "移除插件", "Remove plugin"), Color::Danger) {
                            remove = Some(index);
                        }
                    };
                    if open {
                        plugin.show(cx, zh);
                    }
                };
        });
    }
    if let Some(index) = remove {
        plugins.remove(index);
        *expanded = expanded.and_then(|current| match current.cmp(&index) {
            std::cmp::Ordering::Less => Some(current),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(current - 1),
        });
    }
}

fn calendar_date(date: NaiveDate) -> Option<plico::CalendarDate> {
    plico::CalendarDate::new(
        date.year().try_into().ok()?,
        date.month() as u8,
        date.day() as u8,
    )
}

fn from_calendar(date: plico::CalendarDate) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(
        i32::from(date.year()),
        u32::from(date.month()),
        u32::from(date.day()),
    )
}

const EDIT_DATE_FORMAT: &str = "%Y-%m-%d %H:%M";

fn format_edit_date(date: DateTime<Utc>) -> String {
    date.with_timezone(&Local)
        .format(EDIT_DATE_FORMAT)
        .to_string()
}

impl Edit {
    fn dates(
        &self,
        zh: bool,
    ) -> galgame_core::error::Result<galgame_core::bindings::GameEditDates> {
        let parse = |value: &str| {
            let value = NaiveDateTime::parse_from_str(value.trim(), EDIT_DATE_FORMAT)
                .ok()
                .and_then(|date| Local.from_local_datetime(&date).single())
                .map(|date| date.to_utc());
            value.ok_or_else(|| {
                galgame_core::error::Error::Cloned(
                    tr(
                        zh,
                        "请输入有效的本地时间（YYYY-MM-DD HH:MM）",
                        "Enter a valid local time (YYYY-MM-DD HH:MM)",
                    )
                    .into(),
                )
            })
        };
        Ok(galgame_core::bindings::GameEditDates {
            added: (self.added_time != self.initial_added_time)
                .then(|| parse(&self.added_time))
                .transpose()?,
            last_played: (self.last_played_time != self.initial_last_played_time)
                .then(|| {
                    (!self.last_played_time.trim().is_empty())
                        .then(|| parse(&self.last_played_time))
                        .transpose()
                })
                .transpose()?,
        })
    }
}

#[component]
#[rustfmt::skip]
fn date_field(cx: &mut UiContext, zh: bool, label: &str, calendar_label: &str, value: &mut String) {
    let popup = cx.state(|| std::cell::RefCell::new(PopoverState::default()));
    text(cx, label).font_size(12).weight(600);
    row(cx).width_percent(100.).align(Align::Center).gap(6.) + |cx| {
        text_input_string(cx, label, value).width(0.).grow(1.).height(CONTROL_H).placeholder("YYYY-MM-DD HH:MM");
        let parsed = NaiveDateTime::parse_from_str(value.trim(), EDIT_DATE_FORMAT).ok();
        let day = parsed.map_or_else(|| Local::now().date_naive(), |datetime| datetime.date());
        if let Some(mut day) = calendar_date(day)
            && plico::widgets::date_picker_button(
                cx, calendar_label, tr(zh, "日历", "Calendar"), &mut day, &mut popup.read().borrow_mut(),
            )
            && let Some(date) = from_calendar(day)
        {
            let time = parsed.map(|datetime| datetime.time()).unwrap_or_default();
            *value = date.and_time(time).format(EDIT_DATE_FORMAT).to_string();
        }
    };
}

#[component]
#[rustfmt::skip]
fn daily_record_row(cx: &mut UiContext, zh: bool, date: NaiveDate, minutes: &mut u32, height: f32, compact: bool) -> bool {
    let mut remove = false;
    let remove_label = tr(zh, "移除日期", "Remove date");
    if compact {
        column(cx).width_percent(100.).height(height).gap(4.).padding_x(6.) + |cx| {
            row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
                text(cx, date.to_string()).width(0.).grow(1.).font_size(13).weight(600);
                remove = dialog_icon_button(cx, &icons::TRASH, remove_label, Color::Danger);
            };
            duration_fields(cx, zh, minutes, u32::MAX / 60);
        };
    } else {
        row(cx).width_percent(100.).height(height).padding_x(6.).gap(8.).align(Align::Center) + |cx| {
            text(cx, date.to_string()).width(92.).font_size(13).weight(600);
            column(cx).width(0.).grow(1.) + |cx| {
                duration_fields(cx, zh, minutes, u32::MAX / 60);
            };
            remove = dialog_icon_button(cx, &icons::TRASH, remove_label, Color::Danger);
        };
    }
    remove
}

#[component]
#[rustfmt::skip]
fn duration_fields(cx: &mut UiContext, zh: bool, minutes: &mut u32, max: u32) -> bool {
    let mut hours = f64::from(*minutes / 60);
    let mut remainder = f64::from(*minutes % 60);
    let mut changed = false;
    row(cx).width_percent(100.).align(Align::Center).gap(14.) + |cx| {
        for (index, (label, value, limit)) in [
            (tr(zh, "小时", "Hours"), &mut hours, max / 60),
            (tr(zh, "分钟", "Minutes"), &mut remainder, 59),
        ].into_iter().enumerate() {
            cx.keyed(index as u64, |cx| {
                row(cx).gap(6.).align(Align::Center) + |cx| {
                    changed |= number_input(cx, label, value, 0., f64::from(limit), 1.);
                    text(cx, label).font_size(12).color(Color::Muted);
                };
            });
        }
    };
    if changed {
        *minutes = ((hours as u32) * 60).saturating_add(remainder as u32).min(max);
    }
    changed
}

#[component]
fn field(cx: &mut UiContext, label: &str, value: &mut String) {
    text(cx, label).font_size(12).weight(600);
    text_input_string(cx, label, value)
        .width_percent(100.)
        .height(CONTROL_H);
}

#[component]
#[rustfmt::skip]
fn path_field(cx: &mut UiContext, label: &str, value: &mut String) -> bool {
    let mut clicked = false;
    text(cx, label).font_size(12).weight(600);
    row(cx).width_percent(100.).gap(6.).align(Align::Center) + |cx| {
        text_input_string(cx, label, value).width(0.).grow(1.).height(CONTROL_H);
        clicked = button(cx)
            .aria_label(format!("Choose {label}"))
            .width(CONTROL_H)
            .height(CONTROL_H)
            .padding(0.)
            .children(|cx| {
                icon(cx, &icons::FOLDER).size(15., 15.);
            })
            .response
            .clicked();
    };
    clicked
}
