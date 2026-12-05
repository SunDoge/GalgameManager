use super::*;
use chrono::{Datelike, Days, NaiveDate};
use plico::{Elevation, Position};

struct PluginMetaInfo {
    id: &'static str,
    version: &'static str,
    name_zh: &'static str,
    name_en: &'static str,
    desc_zh: &'static str,
    desc_en: &'static str,
    available: bool,
}

impl Manager {
    #[component]
    #[rustfmt::skip]
    pub(super) fn plugins(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let dark = self.dark;
        let plugins = [
            PluginMetaInfo {
                id: "execute",
                version: "1.0.0",
                name_zh: "执行外部命令",
                name_en: "Run command",
                desc_zh: "游戏启动或退出时执行自定义命令",
                desc_en: "Run a custom command when a game starts or exits",
                available: true,
            },
            PluginMetaInfo {
                id: "autoUpload",
                version: "1.0.0",
                name_zh: "自动上传存档",
                name_en: "Auto upload saves",
                desc_zh: "游戏退出后自动备份并上传当前游戏的存档",
                desc_en: "Automatically back up and upload saves after exiting",
                available: true,
            },
            PluginMetaInfo {
                id: "gameWrapper",
                version: "1.0.0",
                name_zh: "游戏启动包装",
                name_en: "Game wrapper",
                desc_zh: "通过自定义启动器或包装命令运行游戏",
                desc_en: "Launch games through a custom wrapper command",
                available: true,
            },
            PluginMetaInfo {
                id: "localeEmulator",
                version: "1.0.0",
                name_zh: "Locale Emulator",
                name_en: "Locale Emulator",
                desc_zh: "使用指定的区域设置（如日语环境）运行游戏",
                desc_en: "Run games with a selected locale profile",
                available: cfg!(windows),
            },
            PluginMetaInfo {
                id: "translator",
                version: "1.0.0",
                name_zh: "翻译工具",
                name_en: "Translator",
                desc_zh: "游戏启动时自动打开翻译工具",
                desc_en: "Open a translation tool when a game starts",
                available: true,
            },
            PluginMetaInfo {
                id: "voiceSpeedup",
                version: "1.0.0",
                name_zh: "SPEED UP",
                name_en: "SPEED UP",
                desc_zh: "调整游戏语音播放速度",
                desc_en: "Adjust game voice playback speed",
                available: cfg!(windows),
            },
            PluginMetaInfo {
                id: "voiceZerointerrupt",
                version: "1.0.0",
                name_zh: "ZeroInterrupt",
                name_en: "ZeroInterrupt",
                desc_zh: "减少跳过对话时语音被打断的情况",
                desc_en: "Reduce voice interruptions when advancing dialogue",
                available: cfg!(windows),
            },
            PluginMetaInfo {
                id: "wine",
                version: "1.0.0",
                name_zh: "Wine",
                name_en: "Wine",
                desc_zh: "在 Linux 上通过 Wine / Proton 运行 Windows 游戏",
                desc_en: "Run Windows games on Linux via Wine or Proton",
                available: cfg!(target_os = "linux"),
            },
        ];

        column(cx).width_percent(100.).height_percent(100.).padding(16.).gap(16.) + |cx| {
            row(cx).min_height(36.).width_percent(100.).align(Align::Center) + |cx| {
                text(cx, tr(zh, "插件", "Plugins")).font_size(24).weight(700);
            };
            scroll(cx).width_percent(100.).grow(1.).gap(10.).padding_right(6.) + |cx| {
                for (index, plugin) in plugins.into_iter().enumerate() {
                    cx.keyed(index as u64, |cx| {
                        let name = tr(zh, plugin.name_zh, plugin.name_en);
                        let desc = tr(zh, plugin.desc_zh, plugin.desc_en);
                        let expanded = self.expanded_plugin == Some(index);
                        let enabled = self.plugin_enabled[index];

                        column(cx)
                            .width_percent(100.)
                            .radius(10.)
                            .clip(true)
                            .background(card_surface(dark))
                            .border(1., subtle_border(dark))
                            .elevation(Elevation::SUBTLE)
                            + |cx| {
                                row(cx)
                                    .width_percent(100.)
                                    .align(Align::Center)
                                    .padding_x(16.)
                                    .padding_y(12.)
                                    .gap(12.)
                                    + |cx| {
                                        let toggled_expand = button_base(cx, name)
                                            .width(0.)
                                            .grow(1.)
                                            .radius(6.)
                                            .children(|cx| {
                                                column(cx).width_percent(100.).gap(3.) + |cx| {
                                                    row(cx).align(Align::Center).gap(8.) + |cx| {
                                                        text(cx, name).font_size(14).weight(650);
                                                        text(cx, format!("v{}", plugin.version))
                                                            .font_size(11)
                                                            .color(Color::Muted);
                                                        if !plugin.available {
                                                            badge_colored(
                                                                cx,
                                                                tr(zh, "当前平台不可用", "Unavailable on platform"),
                                                                Color::Literal(if dark { 0x451a03 } else { 0xfef3c7 }),
                                                                Color::Literal(if dark { 0xfbbf24 } else { 0xb45309 }),
                                                            );
                                                        }
                                                    };
                                                    text(cx, desc)
                                                        .width_percent(100.)
                                                        .font_size(12)
                                                        .color(Color::Muted)
                                                        .ellipsis(true);
                                                };
                                            })
                                            .response
                                            .clicked();

                                        row(cx).align(Align::Center).gap(8.).shrink(0.) + |cx| {
                                            text(
                                                cx,
                                                if enabled {
                                                    tr(zh, "已启用", "Enabled")
                                                } else {
                                                    tr(zh, "已禁用", "Disabled")
                                                },
                                            )
                                            .font_size(11)
                                            .color(if enabled { Color::Success } else { Color::Muted });
                                            let toggle_label = format!(
                                                "{} {name}",
                                                tr(zh, "启用", "Enable")
                                            );
                                            if switch(cx, toggle_label, &mut self.plugin_enabled[index])
                                                .response()
                                                .changed()
                                            {
                                                self.field(
                                                    "pluginMetadatas",
                                                    plugin.id,
                                                    "enabled",
                                                    serde_json::json!(self.plugin_enabled[index]),
                                                );
                                            }
                                        };

                                        let chevron_clicked = button_base(cx, tr(zh, "展开设置", "Toggle settings"))
                                            .width(CONTROL_H)
                                            .height(CONTROL_H)
                                            .radius(6.)
                                            .children(|cx| {
                                                let hovered = cx.hovered();
                                                row(cx)
                                                    .width_percent(100.)
                                                    .height_percent(100.)
                                                    .radius(6.)
                                                    .align(Align::Center)
                                                    .justify(Justify::Center)
                                                    .background(Color::Control)
                                                    .background_alpha(if hovered { 1. } else { 0. })
                                                    + |cx| {
                                                        icon(
                                                            cx,
                                                            if expanded {
                                                                &icons::CHEVRON_UP
                                                            } else {
                                                                &icons::CHEVRON_DOWN
                                                            },
                                                        )
                                                        .size(16., 16.)
                                                        .color(Color::Muted);
                                                    };
                                            })
                                            .response
                                            .clicked();

                                        if toggled_expand || chevron_clicked {
                                            self.expanded_plugin = (!expanded).then_some(index);
                                        }
                                    };

                                let expand_progress = cx.animate(
                                    "plugin.expand",
                                    f32::from(expanded),
                                    std::time::Duration::from_millis(200),
                                );
                                if expanded || expand_progress > 0.001 {
                                    column(cx)
                                        .width_percent(100.)
                                        .padding(16.)
                                        .gap(12.)
                                        .background(subtle_surface(dark))
                                        .border_top(1., subtle_border(dark))
                                        .opacity(expand_progress)
                                        .translate(0., (1. - expand_progress) * -6.)
                                        .disabled(!expanded)
                                        + |cx| {
                                            if self.backend.is_some() {
                                                let config = serde_json::to_value(
                                                    &galgame_core::db::CONFIG.lock().plugin_metadatas,
                                                )
                                                .unwrap_or_default();
                                                let mut auto = config[plugin.id]["autoAdd"]
                                                    .as_bool()
                                                    .unwrap_or(false);

                                                section_card(
                                                    cx,
                                                    dark,
                                                    tr(zh, "元配置", "Meta configuration"),
                                                    |cx| {
                                                        setting_row(
                                                            cx,
                                                            dark,
                                                            tr(zh, "为新增游戏默认启用", "Enable for new games"),
                                                            Some(tr(
                                                                zh,
                                                                "添加新游戏时自动附加此插件",
                                                                "Automatically attach this plugin when adding a game",
                                                            )),
                                                            false,
                                                            |cx| {
                                                                if switch(cx, tr(zh, "为新增游戏启用", "Enable for new games"), &mut auto)
                                                                    .response()
                                                                    .changed()
                                                                {
                                                                    self.field(
                                                                        "pluginMetadatas",
                                                                        plugin.id,
                                                                        "autoAdd",
                                                                        serde_json::json!(auto),
                                                                    );
                                                                }
                                                            },
                                                        );
                                                        setting_row(
                                                            cx,
                                                            dark,
                                                            tr(zh, "默认参数配置", "Default configuration"),
                                                            Some(tr(
                                                                zh,
                                                                "作为添加到新游戏时的初始参数；单游戏配置在编辑游戏中修改",
                                                                "Used as defaults for new games; per-game overrides live in the game editor",
                                                            )),
                                                            true,
                                                            |cx| {
                                                                if icon_text_button(
                                                                    cx,
                                                                    &icons::SLIDERS_HORIZONTAL,
                                                                    tr(zh, "编辑默认参数", "Edit defaults"),
                                                                    ButtonTone::Default,
                                                                    false,
                                                                ) {
                                                                    self.dialog = dialogs::Dialog::PluginDefaults {
                                                                        plugin: plugin.id,
                                                                        title: name,
                                                                        json: serde_json::to_string_pretty(
                                                                            &config[plugin.id]["configDefaults"],
                                                                        )
                                                                        .unwrap_or_default(),
                                                                    };
                                                                    self.modal.open();
                                                                }
                                                            },
                                                        );
                                                    },
                                                );
                                            } else {
                                                text(
                                                    cx,
                                                    tr(
                                                        zh,
                                                        "预览模式下插件配置为只读",
                                                        "Plugin configuration is read-only in preview mode",
                                                    ),
                                                )
                                                .font_size(12)
                                                .color(Color::Muted);
                                            }
                                        };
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
        let dark = self.dark;
        let tab_labels = if zh {
            ["通用", "游戏", "设备", "外观"]
        } else {
            ["General", "Game", "Device", "Appearance"]
        };
        let header_bg = Color::Literal(if dark { 0x111827 } else { 0xffffff });

        column(cx).width_percent(100.).height_percent(100.) + |cx| {
            // Header bar with title and underlined tab strip (matches Tauri SettingsPage).
            column(cx)
                .width_percent(100.)
                .padding_x(20.)
                .padding_top(14.)
                .padding_bottom(2.)
                .gap(8.)
                .background(header_bg)
                .border_bottom(1., subtle_border(dark))
                + |cx| {
                    text(cx, tr(zh, "设置", "Settings")).font_size(24).weight(700);
                    tabs(cx, &mut self.settings_tab, &tab_labels);
                };

            row(cx).width_percent(100.).height(0.).grow(1.) + |cx| {
                animated_switch(cx, self.settings_tab, |cx, active_tab, _exiting| {
                    scroll(cx).width_percent(100.).height_percent(100.).padding(20.) + |cx| {
                        column(cx).width_percent(100.).max_width(820.).gap(20.) + |cx| match active_tab {
                    0 => {
                        section_card(cx, dark, tr(zh, "存储与同步", "Storage & sync"), |cx| {
                            self.storage_editor(cx);
                            self.sync_options(cx);
                            setting_row(
                                cx,
                                dark,
                                tr(zh, "每日配置快照", "Daily configuration snapshots"),
                                Some(tr(
                                    zh,
                                    "每天自动在远端保留一份配置历史备份",
                                    "Keep a daily snapshot of your configuration on remote storage",
                                )),
                                true,
                                |cx| {
                                    if switch(
                                        cx,
                                        tr(zh, "每日配置快照", "Daily configuration snapshots"),
                                        &mut self.catalog.settings.config_daily_backup,
                                    )
                                    .response()
                                    .changed()
                                    {
                                        self.setting(
                                            "configDailyBackup",
                                            serde_json::json!(
                                                self.catalog.settings.config_daily_backup
                                            ),
                                        );
                                    }
                                },
                            );
                        });
                        section_card(cx, dark, tr(zh, "应用更新", "Updates"), |cx| {
                            setting_row(
                                cx,
                                dark,
                                tr(zh, "启动时检查更新", "Check for updates on startup"),
                                Some(tr(
                                    zh,
                                    "启动应用时自动查询最新版本",
                                    "Automatically check for new releases when starting",
                                )),
                                false,
                                |cx| {
                                    if switch(
                                        cx,
                                        tr(zh, "启动时检查更新", "Check for updates on startup"),
                                        &mut self.catalog.settings.auto_check_update,
                                    )
                                    .response()
                                    .changed()
                                    {
                                        self.setting(
                                            "autoCheckUpdate",
                                            serde_json::json!(
                                                self.catalog.settings.auto_check_update
                                            ),
                                        );
                                    }
                                },
                            );
                            setting_row(
                                cx,
                                dark,
                                tr(zh, "手动检查更新", "Check for updates now"),
                                Some(tr(
                                    zh,
                                    "立即联网检查是否有新版本可用",
                                    "Query for the latest release immediately",
                                )),
                                true,
                                |cx| {
                                    if icon_text_button(
                                        cx,
                                        &icons::REFRESH_CW,
                                        tr(zh, "检查更新", "Check for updates"),
                                        ButtonTone::Default,
                                        self.backend.is_none(),
                                    )
                                        && let Some(backend) = &self.backend
                                    {
                                        backend.check_update();
                                    }
                                },
                            );
                        });
                    },
                    1 => {
                        section_card(cx, dark, tr(zh, "游戏启动与统计", "Game launch & tracking"), |cx| {
                            setting_row(
                                cx,
                                dark,
                                tr(zh, "精确计时", "Precise playtime tracking"),
                                Some(tr(
                                    zh,
                                    "仅在游戏窗口处于前台时累计游玩时长",
                                    "Only count playtime while the game window is focused",
                                )),
                                false,
                                |cx| {
                                    if switch(
                                        cx,
                                        tr(zh, "精确计时", "Precise playtime tracking"),
                                        &mut self.catalog.settings.launch.precision_mode,
                                    )
                                    .response()
                                    .changed()
                                    {
                                        self.field(
                                            "settings",
                                            "launch",
                                            "precisionMode",
                                            serde_json::json!(
                                                self.catalog.settings.launch.precision_mode
                                            ),
                                        );
                                    }
                                },
                            );
                            setting_row(
                                cx,
                                dark,
                                tr(zh, "每日游玩统计", "Daily playtime statistics"),
                                Some(tr(
                                    zh,
                                    "记录每天的游玩时长用于统计页图表展示",
                                    "Record daily playtime for the Statistics charts",
                                )),
                                self.backend.is_none(),
                                |cx| {
                                    if switch(
                                        cx,
                                        tr(zh, "每日游玩统计", "Daily playtime statistics"),
                                        &mut self.catalog.settings.launch.daily_stat,
                                    )
                                    .response()
                                    .changed()
                                    {
                                        self.field(
                                            "settings",
                                            "launch",
                                            "dailyStat",
                                            serde_json::json!(
                                                self.catalog.settings.launch.daily_stat
                                            ),
                                        );
                                    }
                                },
                            );
                            self.game_options(cx);
                        });
                    },
                    2 => {
                        section_card(cx, dark, tr(zh, "设备与路径变量", "Devices & path variables"), |cx| {
                            if self.backend.is_some() {
                                setting_row(
                                    cx,
                                    dark,
                                    tr(zh, "当前设备配置", "Current device"),
                                    Some(tr(
                                        zh,
                                        "修改当前设备名称及用于多设备路径映射的变量",
                                        "Edit this device's name and path variables for multi-device sync",
                                    )),
                                    self.catalog.devices.is_empty(),
                                    |cx| {
                                        if icon_text_button(
                                            cx,
                                            &icons::PENCIL,
                                            tr(zh, "编辑当前设备", "Edit current device"),
                                            ButtonTone::Primary,
                                            false,
                                        ) {
                                            self.open_device();
                                        }
                                    },
                                );
                            }
                            if self.catalog.devices.is_empty() {
                                column(cx).width_percent(100.).padding(16.) + |cx| {
                                    text(cx, tr(zh, "没有配置设备", "No devices configured"))
                                        .font_size(13)
                                        .color(Color::Muted);
                                };
                            }
                            let device_count = self.catalog.devices.len();
                            for (index, device) in self.catalog.devices.iter().enumerate() {
                                let is_last = index + 1 == device_count;
                                cx.keyed(index as u64, |cx| {
                                    let row_wrap = column(cx)
                                        .width_percent(100.)
                                        .padding_x(16.)
                                        .padding_y(12.)
                                        .gap(8.);
                                    let row_wrap = if is_last {
                                        row_wrap
                                    } else {
                                        row_wrap.border_bottom(1., subtle_border(dark))
                                    };
                                    row_wrap + |cx| {
                                        row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
                                            icon(cx, &icons::MONITOR).size(15., 15.).color(Color::Muted);
                                            text(cx, &device.name).font_size(14).weight(650);
                                            if device.variables.is_empty() {
                                                text(cx, tr(zh, "无变量", "No variables"))
                                                    .font_size(11)
                                                    .color(Color::Muted);
                                            }
                                        };
                                        for (variable_index, (name, value)) in
                                            device.variables.iter().enumerate()
                                        {
                                            cx.keyed(variable_index, |cx| {
                                                row(cx).width_percent(100.).align(Align::Center).gap(10.) + |cx| {
                                                    badge_colored(
                                                        cx,
                                                        &format!("{{{name}}}"),
                                                        Color::Selection,
                                                        Color::Info,
                                                    );
                                                    text(cx, value)
                                                        .width(0.)
                                                        .grow(1.)
                                                        .font_size(12)
                                                        .color(Color::Muted)
                                                        .ellipsis(true);
                                                };
                                            });
                                        }
                                    };
                                });
                            }
                        });
                    },
                    _ => {
                        section_card(cx, dark, tr(zh, "界面外观", "Interface"), |cx| {
                            setting_row(
                                cx,
                                dark,
                                tr(zh, "主题模式", "Theme"),
                                Some(tr(zh, "切换浅色或深色界面外观", "Switch between light and dark themes")),
                                false,
                                |cx| {
                                    let mut theme = usize::from(self.dark);
                                    let options = [
                                        (&icons::SUN, tr(zh, "浅色", "Light")),
                                        (&icons::MOON, tr(zh, "深色", "Dark")),
                                    ];
                                    if icon_segmented(cx, &mut theme, &options, dark, false) {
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
                                },
                            );
                            setting_row(
                                cx,
                                dark,
                                tr(zh, "界面语言", "Language"),
                                Some(tr(zh, "切换应用显示语言", "Choose the interface display language")),
                                true,
                                |cx| {
                                    icon(cx, &icons::LANGUAGES).size(16., 16.).color(Color::Muted);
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
                                },
                            );
                        });
                    },
                };
                    };
                });
            };
        };
    }

    pub(super) fn setting(&mut self, name: &str, value: serde_json::Value) {
        if let Some(backend) = &self.backend
            && let Err(error) = backend.patch(serde_json::json!({"settings": {name: value}}))
        {
            self.notify_error(error.to_string());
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
            self.notify_error(error.to_string());
        }
    }

    #[component]
    #[rustfmt::skip]
    pub(super) fn statistics(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let dark = self.dark;
        let header_bg = Color::Literal(if dark { 0x111827 } else { 0xffffff });
        let today = chrono::Local::now().date_naive();

        if !self.catalog.settings.launch.daily_stat {
            column(cx).width_percent(100.).height_percent(100.) + |cx| {
                column(cx)
                    .width_percent(100.)
                    .padding_x(20.)
                    .padding_y(14.)
                    .background(header_bg)
                    .border_bottom(1., subtle_border(dark))
                    + |cx| {
                        text(cx, tr(zh, "统计", "Statistics")).font_size(24).weight(700);
                    };
                column(cx)
                    .width_percent(100.)
                    .grow(1.)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .gap(12.)
                    .padding(24.)
                    + |cx| {
                        icon(cx, &icons::CHART_NO_AXES_COLUMN)
                            .size(48., 48.)
                            .color(Color::Muted);
                        text(
                            cx,
                            tr(
                                zh,
                                "每日游玩统计已关闭。历史数据仍会保留，你可以在设置中重新开启。",
                                "Daily playtime statistics are disabled. Historical data is kept and can be re-enabled in Settings.",
                            ),
                        )
                        .font_size(13)
                        .color(Color::Muted);
                        if plain_button(cx, tr(zh, "前往设置", "Go to Settings"), false) {
                            self.page = Page::Settings;
                            self.settings_tab = 1;
                        }
                    };
            };
            return;
        }

        let dates = if zh { ["周", "月", "年"] } else { ["Week", "Month", "Year"] };
        let mut date = self.stat_date.unwrap_or(today);
        let (start, end, bins) = period(date, self.stat_range);
        let (current_start, _, _) = period(today, self.stat_range);
        let is_current_period = start == current_start;
        let can_go_next = end <= today;

        let mut daily = vec![0_u64; bins];
        let mut series = vec![Vec::new(); bins];
        let mut totals = Vec::new();
        for game in &self.catalog.games {
            let mut total = 0_u64;
            let mut by_month = [0_u64; 12];
            for (key, seconds) in &game.daily_playtime {
                if let Ok(day) = key.parse::<NaiveDate>()
                    && (start..end).contains(&day)
                {
                    let bin = if self.stat_range == 2 {
                        day.month0() as usize
                    } else {
                        (day - start).num_days() as usize
                    };
                    let seconds = u64::from(*seconds);
                    daily[bin] += seconds;
                    if self.stat_range == 2 {
                        by_month[bin] += seconds;
                    } else if seconds != 0 {
                        series[bin].push((game.id, seconds, game_color(game)));
                    }
                    total += seconds;
                }
            }
            if total > 0 {
                if self.stat_range == 2 {
                    let color = game_color(game);
                    for (month, seconds) in by_month.into_iter().enumerate() {
                        if seconds != 0 {
                            series[month].push((game.id, seconds, color));
                        }
                    }
                }
                totals.push((game, total));
            }
        }
        totals.sort_by_key(|(_, total)| std::cmp::Reverse(*total));

        let mut edit_game = None;
        let mut next_hover_game = None;
        let focus_game = self.stat_hover_game;
        let maximum = daily.iter().copied().max().unwrap_or(0).max(3600);
        let total: u64 = daily.iter().sum();

        let period_prefix = match (is_current_period, self.stat_range) {
            (true, 0) => tr(zh, "本周游玩", "This week"),
            (true, 1) => tr(zh, "本月游玩", "This month"),
            (true, _) => tr(zh, "今年游玩", "This year"),
            (false, 0) => tr(zh, "该周游玩", "Week total"),
            (false, 1) => tr(zh, "该月游玩", "Month total"),
            (false, _) => tr(zh, "该年游玩", "Year total"),
        };

        column(cx).width_percent(100.).height_percent(100.) + |cx| {
            column(cx)
                .width_percent(100.)
                .padding_x(20.)
                .padding_y(14.)
                .background(header_bg)
                .border_bottom(1., subtle_border(dark))
                + |cx| {
                    text(cx, tr(zh, "统计", "Statistics")).font_size(24).weight(700);
                };

            column(cx)
                .width_percent(100.)
                .height(0.)
                .grow(1.)
                .padding(20.)
                .align(Align::Center)
                + |cx| {
                    column(cx).width_percent(100.).max_width(896.).height_percent(100.).gap(16.) + |cx| {
                        // Time range toolbar
                        row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
                            row(cx).align(Align::Center).gap(6.) + |cx| {
                                if segmented(cx, &mut self.stat_range, &dates) {
                                    self.stat_date = Some(today);
                                }
                                if !is_current_period
                                    && arrow(
                                        cx,
                                        &icons::ROTATE_CCW,
                                        tr(zh, "回到当前周期", "Back to current period"),
                                        false,
                                    )
                                {
                                    self.stat_date = Some(today);
                                }
                            };
                            column(cx).grow(1.).end();
                            row(cx).align(Align::Center).gap(6.) + |cx| {
                                if arrow(cx, &icons::CHEVRON_LEFT, tr(zh, "上一段", "Previous period"), false) {
                                    date = start.pred_opt().unwrap_or(start);
                                    self.stat_date = Some(date);
                                }
                                text(cx, format!("{} – {}", start, end.pred_opt().unwrap_or(end)))
                                    .font_size(13)
                                    .weight(550)
                                    .tabular_nums(true)
                                    .ellipsis(true);
                                if arrow(
                                    cx,
                                    &icons::CHEVRON_RIGHT,
                                    tr(zh, "下一段", "Next period"),
                                    !can_go_next,
                                ) {
                                    self.stat_date = Some(end);
                                }
                            };
                            column(cx).grow(1.).end();
                            row(cx).align(Align::Center).gap(4.) + |cx| {
                                text(cx, format!("{period_prefix}:"))
                                    .font_size(12)
                                    .color(Color::Muted)
                                    .no_wrap();
                                text(cx, catalog::duration(total as i64))
                                    .font_size(14)
                                    .weight(700)
                                    .tabular_nums(true)
                                    .no_wrap();
                            };
                        };

                        // Stacked bar chart card (~60% height)
                        column(cx)
                            .width_percent(100.)
                            .height(0.)
                            .grow(3.)
                            .min_height(180.)
                            .max_height(380.)
                            .radius(10.)
                            .background(chart_background(dark))
                            .border(1., subtle_border(dark))
                            .padding(16.)
                            .gap(8.)
                            + |cx| {
                                row(cx).width_percent(100.).height(0.).grow(1.).gap(10.) + |cx| {
                                    // Y-axis ticks
                                    column(cx)
                                        .width(44.)
                                        .height_percent(100.)
                                        .padding_bottom(20.)
                                        .justify(Justify::SpaceBetween)
                                        .align(Align::End)
                                        + |cx| {
                                            text(cx, catalog::duration(maximum as i64))
                                                .font_size(10)
                                                .color(Color::Muted)
                                                .tabular_nums(true);
                                            text(cx, catalog::duration((maximum / 2) as i64))
                                                .font_size(10)
                                                .color(Color::Muted)
                                                .tabular_nums(true);
                                            text(cx, "0")
                                                .font_size(10)
                                                .color(Color::Muted)
                                                .tabular_nums(true);
                                        };

                                    // Plot area with gridlines, stacked bars, and X-axis labels
                                    column(cx)
                                        .position(Position::Relative)
                                        .width(0.)
                                        .grow(1.)
                                        .height_percent(100.)
                                        + |cx| {
                                            // Horizontal reference lines (top & middle)
                                            let grid_color = subtle_border(dark);
                                            column(cx)
                                                .position(Position::Absolute)
                                                .inset_left(0.)
                                                .inset_right(0.)
                                                .inset_top(0.)
                                                .height(1.)
                                                .background(grid_color)
                                                .opacity(0.6)
                                                .end();
                                            column(cx)
                                                .position(Position::Absolute)
                                                .inset_left(0.)
                                                .inset_right(0.)
                                                .inset_top(0.)
                                                .inset_bottom(20.)
                                                .justify(Justify::Center)
                                                + |cx| {
                                                    column(cx)
                                                        .width_percent(100.)
                                                        .height(1.)
                                                        .background(grid_color)
                                                        .opacity(0.6)
                                                        .end();
                                                };

                                            // Bar columns
                                            row(cx)
                                                .width_percent(100.)
                                                .height(0.)
                                                .grow(1.)
                                                .gap(if self.stat_range == 1 { 3. } else { 8. })
                                                .align(Align::End)
                                                .border_bottom(1., grid_color)
                                                + |cx| {
                                                    for (index, segments) in series.iter().enumerate() {
                                                        let bin_total = daily[index];
                                                        let tip = format!(
                                                            "{} · {}",
                                                            bin_tooltip_label(start, self.stat_range, index, zh),
                                                            catalog::duration(bin_total as i64),
                                                        );
                                                        cx.keyed(index as u64, |cx| {
                                                            let seg_count = segments.len();
                                                            column(cx)
                                                                .width(0.)
                                                                .grow(1.)
                                                                .height_percent(100.)
                                                                .justify(Justify::End)
                                                                .tooltip(tip)
                                                                + |cx| {
                                                                    for (seg_idx, (id, seconds, color)) in
                                                                        segments.iter().enumerate()
                                                                    {
                                                                        let is_top = seg_idx == 0;
                                                                        let dimmed = focus_game
                                                                            .is_some_and(|f| f != *id);
                                                                        cx.keyed(u64::from(*id), |cx| {
                                                                            let percent =
                                                                                100. * *seconds as f32 / maximum as f32;
                                                                            let bar = column(cx)
                                                                                .width_percent(100.)
                                                                                .height_percent(percent)
                                                                                .shrink(0.)
                                                                                .background(*color)
                                                                                .opacity(if dimmed { 0.2 } else { 1. })
                                                                                .transition(220);
                                                                            let bar = if is_top && seg_count > 0 {
                                                                                bar.radius_top(4.)
                                                                            } else {
                                                                                bar
                                                                            };
                                                                            bar.end();
                                                                        });
                                                                    }
                                                                };
                                                        });
                                                    }
                                                };

                                            // X-axis labels row
                                            row(cx)
                                                .width_percent(100.)
                                                .height(20.)
                                                .padding_top(4.)
                                                .gap(if self.stat_range == 1 { 3. } else { 8. })
                                                .align(Align::Center)
                                                + |cx| {
                                                    for index in 0..bins {
                                                        cx.keyed(index as u64, |cx| {
                                                            let label = bin_axis_label(
                                                                start,
                                                                self.stat_range,
                                                                index,
                                                                zh,
                                                            );
                                                            column(cx)
                                                                .width(0.)
                                                                .grow(1.)
                                                                .align(Align::Center)
                                                                + |cx| {
                                                                    text(cx, label)
                                                                        .font_size(10)
                                                                        .color(Color::Muted)
                                                                        .no_wrap();
                                                                };
                                                        });
                                                    }
                                                };
                                        };
                                };
                            };

                        // Per-game horizontal bars card (~40% height)
                        column(cx)
                            .width_percent(100.)
                            .height(0.)
                            .grow(2.)
                            .min_height(156.)
                            .radius(10.)
                            .padding(16.)
                            .gap(10.)
                            .background(chart_background(dark))
                            .border(1., subtle_border(dark))
                            + |cx| {
                                row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
                                    text(cx, tr(zh, "分游戏时长", "Playtime by game"))
                                        .width(0.)
                                        .grow(1.)
                                        .font_size(14)
                                        .weight(650);
                                    if self.backend.is_some() && !self.catalog.games.is_empty() {
                                        let choices: Vec<_> = self
                                            .catalog
                                            .games
                                            .iter()
                                            .map(|game| {
                                                SelectOption::new(
                                                    u64::from(game.id),
                                                    Some(game.id),
                                                    &game.name,
                                                )
                                            })
                                            .collect();
                                        let label = tr(zh, "选择游戏", "Choose game");
                                        select(
                                            cx,
                                            &mut self.stat_game_picker,
                                            label,
                                            &mut self.stat_game,
                                            &choices,
                                        )
                                        .width(152.)
                                        .max_height(220.)
                                        .placeholder(label)
                                        .response();
                                        let selected = self.stat_game.filter(|selected| {
                                            self.catalog.games.iter().any(|g| g.id == *selected)
                                        });
                                        if icon_text_button(
                                            cx,
                                            &icons::PENCIL,
                                            tr(zh, "编辑记录", "Edit"),
                                            ButtonTone::Default,
                                            selected.is_none(),
                                        ) {
                                            edit_game = selected;
                                        }
                                    }
                                };
                                let longest = totals.first().map_or(1, |(_, total)| *total);
                                scroll(cx).width_percent(100.).grow(1.).gap(4.) + |cx| {
                                    if totals.is_empty() {
                                        column(cx)
                                            .width_percent(100.)
                                            .padding_y(24.)
                                            .align(Align::Center)
                                            + |cx| {
                                                text(
                                                    cx,
                                                    tr(zh, "此时间段没有游玩记录", "No playtime for this period"),
                                                )
                                                .color(Color::Muted)
                                                .font_size(13);
                                            };
                                    }
                                    for (game, seconds) in totals {
                                        let color = game_color(game);
                                        let ratio = (100. * seconds as f32 / longest as f32).max(2.);
                                        cx.keyed(u64::from(game.id), |cx| {
                                            let row_hovered = cx.hovered();
                                            if row_hovered {
                                                next_hover_game = Some(game.id);
                                            }
                                            let hover_bg =
                                                Color::Literal(if dark { 0x1f2937 } else { 0xf1f5f9 });
                                            row(cx)
                                                .width_percent(100.)
                                                .padding_x(8.)
                                                .padding_y(6.)
                                                .radius(8.)
                                                .gap(12.)
                                                .align(Align::Center)
                                                .background(hover_bg)
                                                .background_alpha(if row_hovered { 1. } else { 0. })
                                                .transition(140)
                                                + |cx| {
                                                    // 36x36 rounded cover thumbnail
                                                    column(cx)
                                                        .square(36.)
                                                        .radius(6.)
                                                        .clip(true)
                                                        .shrink(0.)
                                                        + |cx| {
                                                            library::cover(cx, game, 36., 36.);
                                                        };

                                                    // Game name + thin progress bar + duration
                                                    column(cx).width(0.).grow(1.).gap(5.) + |cx| {
                                                        text(cx, &game.name)
                                                            .width_percent(100.)
                                                            .font_size(13)
                                                            .weight(600)
                                                            .color(color)
                                                            .ellipsis(true);
                                                        row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
                                                            column(cx).width(0.).grow(1.) + |cx| {
                                                                column(cx)
                                                                    .width_percent(ratio)
                                                                    .min_width(8.)
                                                                    .height(6.)
                                                                    .radius(999.)
                                                                    .background(color)
                                                                    .transition(260)
                                                                    .end();
                                                            };
                                                            text(cx, catalog::duration(seconds as i64))
                                                                .font_size(11)
                                                                .color(Color::Muted)
                                                                .tabular_nums(true)
                                                                .no_wrap();
                                                        };
                                                    };

                                                    // Direct inline edit button
                                                    if self.backend.is_some()
                                                        && tooltip(
                                                            cx,
                                                            tr(zh, "编辑每日时长", "Edit daily playtime"),
                                                        )
                                                        .children(|cx| {
                                                            button_base(
                                                                cx,
                                                                tr(zh, "编辑每日时长", "Edit daily playtime"),
                                                            )
                                                            .width(28.)
                                                            .height(28.)
                                                            .radius(6.)
                                                            .children(|cx| {
                                                                let btn_hovered = cx.hovered();
                                                                row(cx)
                                                                    .width_percent(100.)
                                                                    .height_percent(100.)
                                                                    .radius(6.)
                                                                    .align(Align::Center)
                                                                    .justify(Justify::Center)
                                                                    .background(Color::Control)
                                                                    .background_alpha(if btn_hovered { 1. } else { 0. })
                                                                    + |cx| {
                                                                        icon(cx, &icons::PENCIL)
                                                                            .size(14., 14.)
                                                                            .color(if btn_hovered {
                                                                                Color::Info
                                                                            } else {
                                                                                Color::Muted
                                                                            });
                                                                    };
                                                            })
                                                            .response
                                                            .clicked()
                                                        })
                                                        .inner
                                                    {
                                                        edit_game = Some(game.id);
                                                    }
                                                };
                                        });
                                    }
                                };
                            };
                    };
                };
        };
        self.stat_hover_game = next_hover_game;
        if let Some(id) = edit_game {
            self.open_daily_stats(id, date);
        }
    }
}

#[component]
pub(super) fn section_card(
    cx: &mut UiContext,
    dark: bool,
    title: &str,
    content: impl FnOnce(&mut UiContext),
) {
    column(cx).width_percent(100.).gap(8.)
        + |cx| {
            text(cx, title)
                .font_size(12)
                .weight(650)
                .color(Color::Muted)
                .padding_x(4.);
            column(cx)
                .width_percent(100.)
                .radius(10.)
                .clip(true)
                .background(card_surface(dark))
                .border(1., subtle_border(dark))
                .elevation(Elevation::SUBTLE)
                + |cx| {
                    content(cx);
                };
        };
}

#[component]
pub(super) fn setting_row(
    cx: &mut UiContext,
    dark: bool,
    label: &str,
    description: Option<&str>,
    is_last: bool,
    control: impl FnOnce(&mut UiContext),
) {
    let container = row(cx)
        .width_percent(100.)
        .padding_x(16.)
        .padding_y(12.)
        .gap(16.)
        .align(Align::Center);
    let container =
        if is_last { container } else { container.border_bottom(1., subtle_border(dark)) };
    container
        + |cx| {
            column(cx).width(0.).grow(1.).gap(2.)
                + |cx| {
                    text(cx, label).font_size(13).weight(550);
                    if let Some(desc) = description {
                        text(cx, desc).font_size(11).color(Color::Muted);
                    }
                };
            row(cx).align(Align::Center).gap(8.).shrink(0.)
                + |cx| {
                    control(cx);
                };
        };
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
    if dark { Color::Literal(0x111827) } else { Color::Literal(0xffffff) }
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

fn bin_axis_label(_start: NaiveDate, range: usize, index: usize, zh: bool) -> String {
    match range {
        0 => {
            let zh_days = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
            let en_days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
            if zh {
                zh_days.get(index).copied().unwrap_or("").to_owned()
            } else {
                en_days.get(index).copied().unwrap_or("").to_owned()
            }
        },
        1 => {
            let day = index + 1;
            if day == 1 || day % 5 == 0 { day.to_string() } else { String::new() }
        },
        _ => {
            let m = index + 1;
            if zh {
                format!("{m}月")
            } else {
                const MONTHS: [&str; 12] = [
                    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov",
                    "Dec",
                ];
                MONTHS.get(index).copied().unwrap_or("").to_owned()
            }
        },
    }
}

fn bin_tooltip_label(start: NaiveDate, range: usize, index: usize, zh: bool) -> String {
    match range {
        0 | 1 => (start + Days::new(index as u64)).to_string(),
        _ => {
            let m = index + 1;
            if zh {
                format!("{}年{m}月", start.year())
            } else {
                format!("{}-{m:02}", start.year())
            }
        },
    }
}

#[component]
fn arrow(cx: &mut UiContext, icon_asset: &SvgAsset, label: &str, disabled: bool) -> bool {
    tooltip(cx, label)
        .children(|cx| {
            button(cx)
                .aria_label(label)
                .disabled(disabled)
                .width(CONTROL_H)
                .height(CONTROL_H)
                .padding(0.)
                .children(|cx| {
                    icon(cx, icon_asset).size(14., 14.);
                })
                .response
                .clicked()
        })
        .inner
}
