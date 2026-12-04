use super::*;
use chrono::{Datelike, Days, NaiveDate};

impl Manager {
    #[component]
    #[rustfmt::skip]
    pub(super) fn plugins(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let plugin_ids = [
            "execute",
            "autoUpload",
            "gameWrapper",
            "localeEmulator",
            "translator",
            "voiceSpeedup",
            "voiceZerointerrupt",
            "wine",
        ];
        let plugins = [
            (
                "执行外部命令",
                "Run command",
                "游戏启动或退出时执行命令",
                "Run a command when a game starts or exits",
            ),
            (
                "自动上传存档",
                "Auto upload saves",
                "自动备份并上传当前游戏的存档",
                "Back up and upload game saves",
            ),
            (
                "游戏启动包装",
                "Game wrapper",
                "通过自定义启动器运行游戏",
                "Start games through a custom wrapper",
            ),
            (
                "Locale Emulator",
                "Locale Emulator",
                "使用指定的区域设置运行游戏",
                "Run games with a selected locale",
            ),
            (
                "翻译工具",
                "Translator",
                "游戏启动时打开翻译工具",
                "Open a translation tool when a game starts",
            ),
            (
                "SPEED UP",
                "SPEED UP",
                "调整游戏语音播放速度",
                "Adjust game voice playback speed",
            ),
            (
                "ZeroInterrupt",
                "ZeroInterrupt",
                "减少语音被打断的情况",
                "Reduce voice interruptions",
            ),
            (
                "Wine",
                "Wine",
                "在 Linux 上运行 Windows 游戏",
                "Run Windows games on Linux",
            ),
        ];
        column(cx).width_percent(100.).height_percent(100.).padding(16.).gap(14.) + |cx| {
            text(cx, tr(zh, "插件", "Plugins")).font_size(24).weight(700);
            scroll(cx).width_percent(100.).grow(1.).gap(8.).padding_right(6.) + |cx| {
                for (index, (name_zh, name_en, description_zh, description_en)) in
                    plugins.into_iter().enumerate()
                {
                    cx.keyed(index as u64, |cx| {
                        let name = tr(zh, name_zh, name_en);
                        let expanded = self.expanded_plugin == Some(index);
                        column(cx).width_percent(100.).padding(12.).gap(10.).radius(8.).border(1., Color::Border)
                        + |cx|
                        {
                            row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
                                column(cx).width(0.).grow(1.).gap(3.) + |cx| {
                                    text(cx, name).font_size(15).weight(700);
                                    text(cx, tr(zh, description_zh, description_en)).font_size(12).color(Color::Muted)
                                        .ellipsis(true);
                                };
                                if switch(cx, tr(zh, "启用", "Enabled"), &mut self.plugin_enabled[index]).response()
                                    .changed() {
                                    self
                                        .field("pluginMetadatas", plugin_ids[index], "enabled", serde_json::json!(self.plugin_enabled[index]));
                                }
                                if button(cx).aria_label(name).width(30.).height(30.).padding(0.).children(|cx| {
                                    icon(cx, &icons::CHEVRON_DOWN).size(15., 15.);
                                }).response.clicked()
                                {
                                    self.expanded_plugin =
                                        (!expanded).then_some(index);
                                }
                            };
                            if expanded {
                                text(cx, tr(zh, "全局设置", "Global settings")).font_size(13).weight(650);
                                if self.backend.is_some() {
                                    let config = serde_json::to_value(&galgame_core::db::CONFIG.lock().plugin_metadatas)
                                        .unwrap_or_default();
                                    let mut auto = config[plugin_ids[index]]["autoAdd"].as_bool().unwrap_or(false);
                                    if setting_toggle(cx, tr(zh, "为新增游戏启用", "Enable for new games"), &mut auto) {
                                        self
                                            .field("pluginMetadatas", plugin_ids[index], "autoAdd", serde_json::json!(auto));
                                    }
                                    if button(cx).text(tr(zh, "编辑默认参数", "Edit default settings")).clicked() {
                                        let plugin = plugin_ids[index];
                                        self.dialog = dialogs::Dialog::PluginDefaults {
                                            plugin,
                                            title: name,
                                            json: serde_json::to_string_pretty(&config[plugin]["configDefaults"])
                                                .unwrap_or_default(),
                                        };
                                        self.modal.open();
                                    }
                                    text(cx, tr(zh, "单游戏配置在编辑游戏中修改", "Edit individual plugin configurations in the game editor"))
                                        .font_size(12).color(Color::Muted);
                                }
                            }
                        };
                    });
                }
            };
        };
    }

    #[component]
    #[rustfmt::skip]
    pub(super) fn settings(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let tabs = if zh { ["通用", "游戏", "设备", "外观"] } else { ["General", "Game", "Device", "Appearance"] };
        column(cx).width_percent(100.).height_percent(100.).padding(16.).gap(16.) + |cx| {
            text(cx, tr(zh, "设置", "Settings")).font_size(24).weight(700);
            segmented(cx, &mut self.settings_tab, &tabs);
            scroll(cx).grow(1.).width_percent(100.).gap(12.)
                + |cx| match self.settings_tab {
                    0 => {
                        column(cx).width_percent(100.).padding(16.).gap(12.).background(Color::Panel).radius(8.)
                        + |cx|
                        {
                            text(cx, tr(zh, "存储", "Storage")).font_size(16).weight(700);
                            self.storage_editor(cx);
                            self.sync_options(cx);
                            if setting_toggle(cx, tr(zh, "每日配置快照", "Daily configuration snapshots"),
                                &mut self.catalog.settings.config_daily_backup) {
                                self.setting(
                                    "configDailyBackup",
                                    serde_json::json!(
                                        self.catalog.settings.config_daily_backup
                                    ),
                                );
                            }
                        };
                        column(cx).width_percent(100.).padding(16.).gap(12.).background(Color::Panel).radius(8.)
                        + |cx|
                        {
                            text(cx, tr(zh, "更新", "Updates")).font_size(16).weight(700);
                            if setting_toggle(cx, tr(zh, "启动时检查更新", "Check for updates on startup"),
                                &mut self.catalog.settings.auto_check_update) {
                                self.setting(
                                    "autoCheckUpdate",
                                    serde_json::json!(
                                        self.catalog.settings.auto_check_update
                                    ),
                                );
                            }
                            if button(cx).text(tr(zh, "检查更新", "Check for updates"))
                                .disabled(self.backend.is_none()).clicked()
                                && let Some(backend) = &self.backend
                            {
                                backend.check_update();
                            }
                        };
                    },
                    1 => {
                        column(cx).width_percent(100.).padding(16.).gap(12.).background(Color::Panel).radius(8.)
                        + |cx|
                        {
                            text(cx, tr(zh, "游戏启动", "Game launch")).font_size(16).weight(700);
                            self.game_options(cx);
                            if setting_toggle(cx, tr(zh, "精确计时", "Precise playtime tracking"),
                                &mut self.catalog.settings.launch.precision_mode) {
                                self.field(
                                    "settings",
                                    "launch",
                                    "precisionMode",
                                    serde_json::json!(
                                        self.catalog.settings.launch.precision_mode
                                    ),
                                );
                            }
                            if setting_toggle(cx, tr(zh, "每日游玩统计", "Daily playtime statistics"),
                                &mut self.catalog.settings.launch.daily_stat) {
                                self.field(
                                    "settings",
                                    "launch",
                                    "dailyStat",
                                    serde_json::json!(
                                        self.catalog.settings.launch.daily_stat
                                    ),
                                );
                            }
                        };
                    },
                    2 => {
                        column(cx).width_percent(100.).padding(16.).gap(12.).background(Color::Panel).radius(8.)
                        + |cx|
                        {
                            text(cx, tr(zh, "设备与路径变量", "Devices and path variables")).font_size(16).weight(700);
                            if self.backend.is_some()
                                && button(cx).text(tr(zh, "编辑当前设备", "Edit current device")).clicked()
                            {
                                self.open_device();
                            }
                            if self.catalog.devices.is_empty() {
                                text(cx, tr(zh, "没有配置设备", "No devices configured")).font_size(13)
                                    .color(Color::Muted);
                            }
                            for (index, device) in self.catalog.devices.iter().enumerate() {
                                cx.keyed(index as u64, |cx| {
                                    text(cx, &device.name).font_size(14).weight(650);
                                    for (variable_index, (name, value)) in
                                        device.variables.iter().enumerate()
                                    {
                                        cx.keyed(variable_index, |cx| {
                                            text(cx, format!("{name}   {value}")).width_percent(100.)
                                                .ellipsis(true).font_size(12).color(Color::Muted);
                                        });
                                    }
                                });
                            }
                        };
                    },
                    _ => {
                        column(cx).width_percent(100.).padding(16.).gap(12.).background(Color::Panel).radius(8.)
                        + |cx|
                        {
                            text(cx, tr(zh, "外观", "Appearance")).font_size(16).weight(700);
                            let mut theme = usize::from(self.dark);
                            let modes =
                                if zh { ["浅色", "深色"] } else { ["Light", "Dark"] };
                            if segmented(cx, &mut theme, &modes) {
                                self.dark = theme == 1;
                                self.field(
                                    "settings",
                                    "appearance",
                                    "theme",
                                    serde_json::json!(if self.dark {
                                        "dark"
                                    } else {
                                        "light"
                                    }),
                                );
                            }
                            let mut locale = usize::from(!zh);
                            if segmented(cx, &mut locale, &["简体中文", "English"]) {
                                self.chinese = locale == 0;
                                self.field(
                                    "settings",
                                    "appearance",
                                    "language",
                                    serde_json::json!(if self.chinese {
                                        "zh-CN"
                                    } else {
                                        "en-US"
                                    }),
                                );
                            }
                        };
                    },
                };
        };
    }

    pub(super) fn setting(&mut self, name: &str, value: serde_json::Value) {
        if let Some(backend) = &self.backend
            && let Err(error) = backend.patch(serde_json::json!({"settings": {name: value}}))
        {
            self.status = Some(error.to_string());
        }
    }

    pub(super) fn field(
        &mut self,
        section: &str,
        key: &str,
        field: &str,
        value: serde_json::Value,
    ) {
        if let Some(backend) = &self.backend
            && let Err(error) = backend.update_config_field(section, key, field, value)
        {
            self.status = Some(error.to_string());
        }
    }

    #[component]
    #[rustfmt::skip]
    pub(super) fn statistics(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let dates = if zh { ["周", "月", "年"] } else { ["Week", "Month", "Year"] };
        let mut date = self.stat_date.unwrap_or_else(|| chrono::Local::now().date_naive());
        let (start, end, bins) = period(date, self.stat_range);
        let mut daily = vec![0_u64; bins];
        let mut series = vec![Vec::new(); bins];
        let mut totals = Vec::new();
        for game in &self.catalog.games {
            let mut total = 0_u64;
            for (key, seconds) in &game.daily_playtime {
                if let Ok(day) = key.parse::<NaiveDate>()
                    && (start..end).contains(&day)
                {
                    let bin = if self.stat_range == 2 {
                        day.month0() as usize
                    } else {
                        (day - start).num_days() as usize
                    };
                    daily[bin] += u64::from(*seconds);
                    if *seconds != 0 {
                        series[bin].push((game.id, *seconds, game_color(game)));
                    }
                    total += u64::from(*seconds);
                }
            }
            if total > 0 {
                totals.push((game, total));
            }
        }
        totals.sort_by_key(|(_, total)| std::cmp::Reverse(*total));
        let mut edit_game = None;
        let maximum = daily.iter().copied().max().unwrap_or(0).max(3600);
        let total: u64 = daily.iter().sum();
        column(cx).width_percent(100.).height_percent(100.).padding(16.).gap(14.) + |cx| {
            row(cx).width_percent(100.).align(Align::Center).gap(6.) + |cx| {
                segmented(cx, &mut self.stat_range, &dates);
                column(cx).grow(1.).end();
                if arrow(cx, &icons::CHEVRON_LEFT, tr(zh, "上一段", "Previous period")) {
                    date = start.pred_opt().unwrap_or(start);
                    self.stat_date = Some(date);
                }
                text(cx, format!("{} – {}", start, end.pred_opt().unwrap_or(end))).font_size(12).ellipsis(true);
                if arrow(cx, &icons::CHEVRON_RIGHT, tr(zh, "下一段", "Next period")) {
                    self.stat_date = Some(end);
                }
                column(cx).grow(1.).end();
                text(cx, catalog::duration(total as i64)).font_size(14).weight(650);
            };
            column(cx).width_percent(100.).grow(1.).min_height(132.).radius(8.)
                .background(chart_background(self.dark)).border(1., Color::Border).padding(14.).gap(8.) + |cx|
            {
                text(cx, tr(zh, "游玩时长", "Playtime")).font_size(12).weight(650);
                row(cx).width_percent(100.).grow(1.).gap(3.).align(Align::End).border_bottom(1., Color::Border) + |cx| {
                    for (index, segments) in series.iter().enumerate() {
                        cx.keyed(index as u64, |cx| {
                            column(cx).width(0.).grow(1.).height_percent(100.).justify(Justify::End) + |cx| {
                                for (id, seconds, color) in segments {
                                    cx.keyed(u64::from(*id), |cx| {
                                        let percent =
                                            100. * *seconds as f32 / maximum as f32;
                                        column(cx).width_percent(100.).height_percent(percent)
                                            .shrink(0.).background(*color)
                                            .aria_label(&catalog::duration(i64::from(*seconds))).end();
                                    });
                                }
                            };
                        });
                    }
                };
            };
            column(cx).width_percent(100.).height(182.).radius(8.).padding(14.).gap(8.)
                .background(chart_background(self.dark)).border(1., Color::Border) + |cx|
            {
                row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
                    text(cx, tr(zh, "分游戏时长", "Time by game")).width(0.).grow(1.).font_size(13).weight(700);
                    if self.backend.is_some() && !self.catalog.games.is_empty() {
                        let choices: Vec<_> = self.catalog.games.iter().map(|game| {
                            SelectOption::new(u64::from(game.id), Some(game.id), &game.name)
                        }).collect();
                        let label = tr(zh, "选择游戏", "Choose a game");
                        select(
                            cx,
                            &mut self.stat_game_picker,
                            label,
                            &mut self.stat_game,
                            &choices,
                        ).width(152.).max_height(220.).placeholder(label).response();
                        let selected = self.stat_game.filter(|selected| {
                            self.catalog.games.iter().any(|g| g.id == *selected)
                        });
                        if button(cx).text(tr(zh, "编辑记录", "Edit entries")).disabled(selected.is_none())
                            .clicked()
                        {
                            edit_game = selected;
                        }
                    }
                };
                let longest = totals.first().map_or(1, |(_, total)| *total);
                scroll(cx).width_percent(100.).grow(1.).gap(6.) + |cx| {
                    if totals.is_empty() {
                        text(cx, tr(zh, "此时间段没有游玩记录", "No playtime for this period")).color(Color::Muted).font_size(13);
                    }
                    for (game, seconds) in totals {
                        cx.keyed(u64::from(game.id), |cx| {
                            row(cx).width_percent(100.).height(26.).gap(10.).align(Align::Center) + |cx| {
                                text(cx, &game.name).width(132.).font_size(12).ellipsis(true);
                                column(cx).width(0.).grow(1.) + |cx| {
                                    column(cx).width_percent(
                                        100. * seconds as f32
                                            / longest as f32,
                                    ).height(5.).radius(3.).background(game_color(game)).end();
                                };
                                text(cx, catalog::duration(seconds as i64)).font_size(11)
                                    .color(Color::Muted);
                            };
                        });
                    }
                };
            };
        };
        if let Some(id) = edit_game {
            self.open_daily_stats(id, date);
        }
    }
}

fn game_color(game: &Game) -> Color {
    const COLORS: [u32; 8] = [
        0x3977c6, 0x61b3db, 0xd9a588, 0xb966ac, 0x73a798, 0xb1b2db, 0xcca760, 0xc86f81,
    ];
    let color = game
        .cover_color
        .as_deref()
        .and_then(|color| color.strip_prefix('#'))
        .filter(|color| color.len() == 6)
        .and_then(|color| u32::from_str_radix(color, 16).ok())
        .unwrap_or(COLORS[game.id as usize % COLORS.len()]);
    Color::Literal(color)
}

fn chart_background(dark: bool) -> Color {
    if dark { Color::Literal(0x111827) } else { Color::Literal(0xf8fafc) }
}

fn period(date: NaiveDate, range: usize) -> (NaiveDate, NaiveDate, usize) {
    match range {
        0 => {
            let start = date - Days::new(u64::from(date.weekday().num_days_from_monday()));
            (start, start + Days::new(7), 7)
        },
        1 => {
            let start = date.with_day(1).expect("the first day exists");
            let end = (start + Days::new(32))
                .with_day(1)
                .expect("the first day exists");
            (start, end, (end - start).num_days() as usize)
        },
        _ => {
            let start = date.with_ordinal(1).expect("the first day exists");
            (
                start,
                start
                    .with_year(start.year() + 1)
                    .expect("the next year exists"),
                12,
            )
        },
    }
}

#[component]
fn arrow(cx: &mut UiContext, icon_asset: &SvgAsset, label: &str) -> bool {
    button(cx)
        .aria_label(label)
        .width(30.)
        .height(30.)
        .padding(0.)
        .children(|cx| {
            icon(cx, icon_asset).size(14., 14.);
        })
        .response
        .clicked()
}

#[component]
fn setting_toggle(cx: &mut UiContext, label: &str, enabled: &mut bool) -> bool {
    switch(cx, label, enabled).response().changed()
}
