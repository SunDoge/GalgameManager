use super::*;

#[derive(Default)]
pub(super) enum Dialog {
    #[default]
    None,
    Edit(Edit),
    Saves(u32),
    RemoveGame(u32),
    DailyStats {
        id: u32,
        date: String,
        seconds: u32,
    },
    ClearDailyStats,
    PluginDefaults {
        plugin: &'static str,
        title: &'static str,
        json: String,
    },
    ForceSync {
        upload: bool,
    },

    Steam,
    Device {
        name: String,
        variables: String,
    },
}

#[derive(Default)]
pub(super) struct Edit {
    id: Option<u32>,
    name: String,
    exe: String,
    image: String,
    save_paths: String,
    plugins: String,
    original_plugins: String,
    playtime_minutes: u32,
    initial_minutes: u32,
    show_plugins: bool,
    pending_cover: Option<(u64, String, String)>,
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
        let plugins = id
            .filter(|_| self.backend.is_some())
            .and_then(|id| {
                let config = galgame_core::db::CONFIG.lock();
                config
                    .get_game_by_id(id)
                    .ok()
                    .and_then(|game| serde_json::to_string_pretty(&game.plugins).ok())
            })
            .unwrap_or_else(|| "[]".into());
        self.dialog = Dialog::Edit(Edit {
            id,
            name: game.map(|g| g.name.clone()).unwrap_or_default(),
            exe: game
                .and_then(|g| g.excutable_path.clone())
                .unwrap_or_default(),
            image: game.and_then(|g| g.image_url.clone()).unwrap_or_default(),
            save_paths: game.map(|g| g.save_paths.join("\n")).unwrap_or_default(),
            original_plugins: plugins.clone(),
            plugins,
            playtime_minutes: initial_minutes,
            initial_minutes,
            show_plugins: false,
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

    pub(super) fn open_daily_stats(&mut self, id: u32, date: chrono::NaiveDate) {
        let date = date.to_string();
        let seconds = self
            .catalog
            .games
            .iter()
            .find(|game| game.id == id)
            .and_then(|game| game.daily_playtime.get(&date))
            .copied()
            .unwrap_or_default();
        self.dialog = Dialog::DailyStats { id, date, seconds };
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
            self.dialog = Dialog::Steam;
            self.modal.open();
            backend.list_steam();
        }
    }

    pub(super) fn open_device(&mut self) {
        let config = galgame_core::db::CONFIG.lock();
        let device = config.get_device();
        self.dialog = Dialog::Device {
            name: device.map(|d| d.name.clone()).unwrap_or_default(),
            variables: device
                .and_then(|d| serde_json::to_string_pretty(&d.variables).ok())
                .unwrap_or_else(|| "{}".into()),
        };
        self.modal.open();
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
            Picker::Executable => EffectPayload::DialogOpen(Default::default()),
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
                    Picker::SaveDirectory => {
                        if !edit.save_paths.lines().any(|saved| saved == path) {
                            if !edit.save_paths.is_empty() {
                                edit.save_paths.push('\n');
                            }
                            edit.save_paths.push_str(&path);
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
                modal(cx, &mut self.modal).width(width).title(title) + |cx| {
                    column(cx).width_percent(100.).gap(14.) + |cx| {
                        row(cx).width_percent(100.).gap(16.) + |cx| {
                            if width >= 450. {
                                column(cx).width(132.).radius(8.).clip(true) + |cx| {
                                    if let Some(game) = game {
                                        library::cover(cx, game, 132., 192.);
                                    } else {
                                        library::cover(cx, &Game::default(), 132., 192.);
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
                                row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
                                    text(cx, label).width(0.).grow(1.).font_size(12).weight(600);
                                    if icon_text_button(
                                        cx,
                                        &icons::FOLDER_PLUS,
                                        tr(zh, "添加目录", "Add folder"),
                                        ButtonTone::Default,
                                        false,
                                    ) {
                                        picker_request =
                                            Some(Picker::SaveDirectory);
                                    }
                                };
                                text_area(cx, label, &mut edit.save_paths).width_percent(100.)
                                    .height(68.);
                            };
                        };
                        if edit.id.is_some() {
                            let label =
                                tr(zh, "总游玩时长（分钟）", "Total playtime (minutes)");
                            text(cx, label).font_size(12);
                            let mut minutes = f64::from(edit.playtime_minutes);
                            if number_input(cx, label, &mut minutes, 0., f64::from(u32::MAX), 1.) {
                                edit.playtime_minutes = minutes as u32;
                            }
                        }
                        if let Some(status) = self.status.as_ref() {
                            text(cx, status).width_percent(100.).font_size(12).ellipsis(true)
                                .color(Color::Danger);
                        }
                        if connected && edit.id.is_some() {
                            if icon_text_button(
                                cx,
                                &icons::PUZZLE,
                                tr(zh, "游戏插件配置", "Game plugins"),
                                ButtonTone::Default,
                                false,
                            ) {
                                edit.show_plugins = !edit.show_plugins;
                            }
                            if edit.show_plugins {
                                text_area(cx, "Plugin configuration (JSON)", &mut edit.plugins).width_percent(100.).height(86.);
                            }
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
                        if let Some((_, local, remote)) = &self.archives {
                            let has_remote =
                                self.catalog.settings.storage.provider.selection() != 0;
                            let merged = merge_archives(local, remote);
                            scroll(cx).width_percent(100.).height(260.).gap(6.) + |cx| {
                                if merged.is_empty() {
                                    column(cx)
                                        .width_percent(100.)
                                        .padding_y(40.)
                                        .align(Align::Center)
                                        + |cx| {
                                            text(cx, tr(zh, "没有存档备份", "No backups yet"))
                                                .font_size(13)
                                                .color(Color::Muted);
                                        };
                                }
                                for (index, item) in merged.iter().enumerate() {
                                    cx.keyed(index as u64, |cx| {
                                        if let Some(action) = archive_row(cx, item, zh, dark, has_remote) {
                                            archive_action = Some((id, action));
                                        }
                                    });
                                }
                            };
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
                        if self.confirm_archive.is_some() {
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
                                    text(
                                        cx,
                                        tr(
                                            zh,
                                            "确认覆盖当前存档或删除所选备份？",
                                            "Confirm replacing current saves or deleting this backup?",
                                        ),
                                    )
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
            Dialog::Steam => {
                modal(cx, &mut self.modal).width(width).title(tr(zh, "导入 Steam 游戏", "Import Steam games")) + |cx| {
                    scroll(cx).width_percent(100.).height(280.).gap(8.)
                        + |cx| match &self.steam_games {
                            None => {
                                text(cx, tr(zh, "扫描中…", "Scanning library…"));
                            },
                            Some(games) if games.is_empty() => {
                                text(cx, tr(zh, "没有可导入的游戏", "No games available to import"));
                            },
                            Some(games) => {
                                for game in games {
                                    cx.keyed(u64::from(game.appid), |cx| {
                                        row(cx).width_percent(100.).gap(8.).align(Align::Center) + |cx| {
                                            text(cx, &game.name).width(0.).grow(1.).ellipsis(true);
                                            if button(cx).text(tr(zh, "导入", "Import")).clicked()
                                                && let Some(backend) = &self.backend
                                            {
                                                match backend.import_steam(game.clone()) {
                                                    Ok(()) => close = true,
                                                    Err(error) => {
                                                        self.status = Some(error.to_string())
                                                    },
                                                }
                                            }
                                        };
                                    });
                                }
                            },
                        };
                    if let Some(status) = self.status.as_deref() {
                        text(cx, status).font_size(12).color(Color::Muted);
                    }
                };
            },
            Dialog::Device { name, variables } => {
                modal(cx, &mut self.modal).width(width).title(tr(zh, "编辑当前设备", "Edit current device")) + |cx| {
                    column(cx).width_percent(100.).gap(12.) + |cx| {
                        field(cx, tr(zh, "设备名称", "Device name"), name);
                        let label = tr(zh, "路径变量（JSON）", "Path variables (JSON)");
                        text(cx, label).font_size(12).weight(600);
                        text_area(cx, label, variables).width_percent(100.).height(160.);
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
                                if icon_text_button(
                                    cx,
                                    &icons::SAVE,
                                    tr(zh, "保存设备", "Save device"),
                                    ButtonTone::Primary,
                                    false,
                                )
                                    && let Some(backend) = &self.backend
                                {
                                    match serde_json::from_str(variables).map_err(Into::into).and_then(|parsed| {
                                        galgame_core::bindings::edit_current_device(&backend.host, name.clone(), parsed)
                                    }) {
                                        Ok(()) => close = true,
                                        Err(error) => self.status = Some(error.to_string()),
                                    }
                                }
                            };
                    };
                };
            },
            Dialog::DailyStats { id, date, seconds } => {
                let id = *id;
                modal(cx, &mut self.modal).width(width).title(tr(zh, "编辑每日时长", "Edit daily playtime")) + |cx| {
                    column(cx).width_percent(100.).gap(12.) + |cx| {
                        let label = tr(zh, "日期（YYYY-MM-DD）", "Date (YYYY-MM-DD)");
                        let before = date.clone();
                        field(cx, label, date);
                        if before != *date {
                            *seconds = self.catalog.games.iter().find(|game| game.id == id)
                                .and_then(|game| game.daily_playtime.get(date)).copied().unwrap_or_default();
                        }
                        let label = tr(zh, "时长（秒，0 表示移除记录）", "Playtime (seconds, 0 to remove)");
                        text(cx, label).font_size(12).weight(600);
                        let mut value = f64::from(*seconds);
                        if number_input(cx, label, &mut value, 0., f64::from(u32::MAX), 1.) {
                            *seconds = value as u32;
                        }
                        let parsed = date.parse::<chrono::NaiveDate>().ok();
                        row(cx)
                            .width_percent(100.)
                            .padding_top(10.)
                            .border_top(1., subtle_border(self.dark))
                            .gap(8.)
                            .justify(Justify::End)
                            + |cx| {
                                close |= plain_button(cx, tr(zh, "取消", "Cancel"), false);
                                if icon_text_button(
                                    cx,
                                    &icons::SAVE,
                                    tr(zh, "保存", "Save"),
                                    ButtonTone::Primary,
                                    parsed.is_none(),
                                )
                                    && let (Some(date), Some(backend)) = (parsed, &self.backend)
                                {
                                    match galgame_core::bindings::set_daily_playtime(&backend.host, id, date, *seconds) {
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
            Dialog::PluginDefaults {
                plugin,
                title,
                json,
            } => {
                modal(cx, &mut self.modal).width(width).title(*title) + |cx| {
                    column(cx).width_percent(100.).gap(12.) + |cx| {
                        let label = tr(zh, "默认参数（JSON）", "Default settings (JSON)");
                        text(cx, label).font_size(12).weight(600);
                        text_area(cx, label, json).height(180.).width_percent(100.);
                        row(cx)
                            .width_percent(100.)
                            .padding_top(10.)
                            .border_top(1., subtle_border(self.dark))
                            .gap(8.)
                            .justify(Justify::End)
                            + |cx| {
                                close |= plain_button(cx, tr(zh, "取消", "Cancel"), false);
                                if icon_text_button(
                                    cx,
                                    &icons::SAVE,
                                    tr(zh, "保存", "Save"),
                                    ButtonTone::Primary,
                                    false,
                                )
                                    && let Some(backend) = &self.backend
                                {
                                    let result = serde_json::from_str(json).map_err(Into::into).and_then(|config| {
                                        backend.update_config_field("pluginMetadatas", plugin, "configDefaults",
                                            config)
                                    });
                                    match result {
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
        let plugins = (edit.plugins != edit.original_plugins)
            .then(|| serde_json::from_str(&edit.plugins))
            .transpose()?;
        backend.edit_game(galgame_core::bindings::GameEdit {
            id: edit.id,
            name: edit.name.trim().to_owned(),
            executable: nonempty(&edit.exe),
            cover: nonempty(&edit.image),
            save_paths: edit.save_paths.lines().filter_map(nonempty).collect(),
            plugins,
            steam: None,
            playtime_minutes: (edit.playtime_minutes != edit.initial_minutes)
                .then_some(edit.playtime_minutes),
        })?;
        Ok(())
    }

    fn save_preview(&mut self, edit: Edit) {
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
        if edit.playtime_minutes != edit.initial_minutes {
            game.use_time.0 =
                i64::from(edit.playtime_minutes) * 60 + game.use_time.0.rem_euclid(60);
        }
        game.excutable_path = (!edit.exe.trim().is_empty()).then_some(edit.exe);
        game.image_url = (!edit.image.trim().is_empty()).then_some(edit.image);
        game.save_paths = edit
            .save_paths
            .lines()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect();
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
            tr(zh, "已同步", "Synced"),
            Color::Literal(if dark { 0x064e3b } else { 0xd1fae5 }),
            Color::Literal(if dark { 0x34d399 } else { 0x047857 }),
        ),
        ArchiveStatus::LocalOnly => (
            tr(zh, "仅本地", "Local"),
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
        .min_height(44.)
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
                if archive_icon_btn(cx, &icons::UNDO_2, tr(zh, "恢复存档", "Restore"), Color::Info) {
                    action = Some(ArchiveAction::Run(SaveAction::Restore(item.name.clone())));
                }
                if has_remote
                    && item.status == ArchiveStatus::LocalOnly
                    && archive_icon_btn(cx, &icons::CLOUD_UPLOAD, tr(zh, "上传到远端", "Upload"), Color::Success)
                {
                    action = Some(ArchiveAction::Run(SaveAction::Upload(item.name.clone())));
                }
            } else if archive_icon_btn(cx, &icons::CLOUD_DOWNLOAD, tr(zh, "下载到本地", "Download"), Color::Info) {
                action = Some(ArchiveAction::Run(SaveAction::Download(item.name.clone())));
            }
            if archive_icon_btn(cx, &icons::PENCIL, tr(zh, "重命名", "Rename"), Color::Muted) {
                action = Some(ArchiveAction::Rename {
                    local: has_local,
                    name: item.name.clone(),
                });
            }
            if archive_icon_btn(cx, &icons::TRASH, tr(zh, "删除", "Delete"), Color::Danger) {
                action = Some(ArchiveAction::Run(if has_local {
                    SaveAction::DeleteLocal(item.name.clone())
                } else {
                    SaveAction::DeleteRemote(item.name.clone())
                }));
            }
        };
    action
}

#[component]
fn archive_icon_btn(cx: &mut UiContext, asset: &SvgAsset, label: &str, color: Color) -> bool {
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
