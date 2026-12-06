use std::time::Duration;

use chrono::{Datelike, Days, NaiveDate};
use plico::{Elevation, Position};

use super::{
    plugin_editor::{PluginDraft, PluginKind},
    *,
};

struct PluginMetaInfo {
    kind: PluginKind,
    version: &'static str,
    desc_zh: &'static str,
    desc_en: &'static str,
}

impl Manager {
    #[component]
    #[rustfmt::skip]
    pub(super) fn plugins(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let dark = self.dark;
        let plugins = [
            PluginMetaInfo {
                kind: PluginKind::Execute,
                version: "1.4.4",
                desc_zh: "游戏启动或退出时执行自定义命令",
                desc_en: "Run a custom command when a game starts or exits",
            },
            PluginMetaInfo {
                kind: PluginKind::AutoUpload,
                version: "1.4.4",
                desc_zh: "游戏退出后自动备份并上传当前游戏的存档",
                desc_en: "Automatically back up and upload saves after exiting",
            },
            PluginMetaInfo {
                kind: PluginKind::GameWrapper,
                version: "1.4.4",
                desc_zh: "通过自定义启动器或包装命令运行游戏",
                desc_en: "Launch games through a custom wrapper command",
            },
            PluginMetaInfo {
                kind: PluginKind::LocaleEmulator,
                version: "2.5.0.1",
                desc_zh: "使用指定的区域设置（如日语环境）运行游戏",
                desc_en: "Run games with a selected locale profile",
            },
            PluginMetaInfo {
                kind: PluginKind::Translator,
                version: "1.4.4",
                desc_zh: "游戏启动时自动打开翻译工具",
                desc_en: "Open a translation tool when a game starts",
            },
            PluginMetaInfo {
                kind: PluginKind::VoiceSpeedup,
                version: "1.4.4",
                desc_zh: "调整游戏语音播放速度",
                desc_en: "Adjust game voice playback speed",
            },
            PluginMetaInfo {
                kind: PluginKind::VoiceZerointerrupt,
                version: "1.4.4",
                desc_zh: "减少跳过对话时语音被打断的情况",
                desc_en: "Reduce voice interruptions when advancing dialogue",
            },
            PluginMetaInfo {
                kind: PluginKind::Wine,
                version: "1.4.4",
                desc_zh: "在 Linux 上通过 Wine / Proton 运行 Windows 游戏",
                desc_en: "Run Windows games on Linux via Wine or Proton",
            },
        ];

        column(cx).width_percent(100.).height_percent(100.).padding(16.).gap(16.) + |cx| {
            row(cx).min_height(36.).width_percent(100.).align(Align::Center) + |cx| {
                text(cx, tr(zh, "插件", "Plugins")).font_size(24).weight(700);
            };
            scroll(cx).width_percent(100.).grow(1.).gap(10.).padding_right(6.) + |cx| {
                for (index, plugin) in plugins.into_iter().enumerate() {
                    cx.keyed(index as u64, |cx| {
                        let kind = plugin.kind;
                        let name = kind.name(zh);
                        let desc = tr(zh, plugin.desc_zh, plugin.desc_en);
                        let expanded = self.expanded_plugin == Some(index);
                        let enabled = self.plugin_enabled[index];

                        column(cx)
                            .width_percent(100.)
                            .shrink(0.)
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
                                                        if !kind.available() {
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
                                                    kind.key(),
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
                                            self.status = None;
                                            self.plugin_defaults = if !expanded && self.backend.is_some() {
                                                let config = galgame_core::db::CONFIG.lock();
                                                Some(PluginDraft::new(kind.default_instance(&config.plugin_metadatas)))
                                            } else {
                                                None
                                            };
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
                                                let mut auto = config[kind.key()]["autoAdd"]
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
                                                                        kind.key(),
                                                                        "autoAdd",
                                                                        serde_json::json!(auto),
                                                                    );
                                                                }
                                                            },
                                                        );
                                                    },
                                                );
                                                if let Some(draft) = self.plugin_defaults.as_mut().filter(|draft| draft.kind() == kind) {
                                                    let mut save = false;
                                                    section_card(cx, dark, tr(zh, "默认配置", "Default configuration"), |cx| {
                                                        column(cx).width_percent(100.).padding(12.).gap(10.) + |cx| {
                                                            draft.show(cx, zh);
                                                            if let Some(status) = &self.status {
                                                                text(cx, status).font_size(12).color(Color::Danger);
                                                            }
                                                            save = icon_text_button(cx, &icons::SAVE, tr(zh, "保存默认配置", "Save defaults"), ButtonTone::Primary, false);
                                                        };
                                                    });
                                                    if save && let Some(backend) = &self.backend {
                                                        self.status = draft.value(zh).and_then(|config| {
                                                            backend.update_config_field("pluginMetadatas", kind.key(), "configDefaults", config)
                                                        }).err().map(|error| error.to_string());
                                                        if self.status.is_none() {
                                                            self.notify_success(tr(zh, "已保存默认配置", "Defaults saved"));
                                                        }
                                                    }
                                                }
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
                    row(cx).width_percent(100.).justify(Justify::Center) + |cx| {
                        row(cx).width(if zh { 220. } else { 300. }) + |cx| {
                            tabs(cx, &mut self.settings_tab, &tab_labels);
                        };
                    };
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
                    2 => self.device_settings(cx),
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

    #[component]
    #[rustfmt::skip]
    fn device_settings(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let dark = self.dark;
        let Some(backend) = &self.backend else {
            text(cx, tr(zh, "没有配置设备", "No devices configured")).color(Color::Muted);
            return;
        };
        let editor = self.device_editor.get_or_insert_with(DeviceEditor::load);
        let uid = *galgame_core::db::device::DEVICE_UID;
        let [width, height] = cx.viewport_size();
        let name_width = (width * 0.3).clamp(100., 250.);
        let variable_rows = (((height - 330.) / (CONTROL_H + 8.)) as usize).clamp(3, 10);
        section_card(cx, dark, tr(zh, "设备信息", "Device information"), |cx| {
            setting_row(cx, dark, tr(zh, "设备名称", "Device name"), None, false, |cx| {
                text_input_string(cx, tr(zh, "设备名称", "Device name"), &mut editor.name)
                    .width(name_width).height(CONTROL_H);
            });
            row(cx).width_percent(100.).padding_x(16.).padding_y(12.).gap(8.).align(Align::Center) + |cx| {
                icon(cx, &icons::MONITOR).size(14., 14.).color(Color::Muted);
                text(cx, "UUID").width(0.).grow(1.).font_size(13).weight(550);
                text(cx, uid).max_width(name_width + 45.).ellipsis(true).font_size(12).color(Color::Muted);
            };
        });
        let mut saved = false;
        section_card(cx, dark, tr(zh, "路径变量", "Path variables"), |cx| {
            column(cx).width_percent(100.).padding(12.).gap(8.) + |cx| {
                plugin_editor::pairs_editor(cx, &mut editor.variables, zh, tr(zh, "在路径中使用 {变量名}", "Use {variable} in paths"), tr(zh, "添加变量", "Add variable"), tr(zh, "变量名", "Variable name"), Some(variable_rows), |cx, value| {
                    let label = tr(zh, "变量值", "Variable value");
                    text_input_string(cx, label, value).placeholder(label).width_percent(100.).height(CONTROL_H);
                });
                let dirty = editor.is_dirty();
                if let Some(error) = editor.error.as_deref() {
                    text(cx, error).font_size(12).color(Color::Danger);
                }
                if dirty {
                    row(cx).width_percent(100.).justify(Justify::End).gap(8.) + |cx| {
                        if plain_button(cx, tr(zh, "取消", "Cancel"), false) {
                            *editor = DeviceEditor::load();
                        }
                        if icon_text_button(cx, &icons::SAVE, tr(zh, "保存设备", "Save device"), ButtonTone::Primary, false) {
                            let result = plugin_editor::collect_pairs(&editor.variables, zh).and_then(|variables| {
                                galgame_core::bindings::edit_current_device(&backend.host, editor.name.clone(), variables)
                            });
                            match result {
                                Ok(()) => {
                                    *editor = DeviceEditor::load();
                                    saved = true;
                                },
                                Err(error) => editor.error = Some(error.to_string()),
                            }
                        }
                    };
                }
            };
        });
        if saved {
            self.notify_success(tr(zh, "已保存设备", "Device saved"));
        }
        for device in self.catalog.devices.iter().filter(|device| device.uid != uid) {
            section_card(cx, dark, &device.name, |cx| {
                column(cx).width_percent(100.).gap(6.) + |cx| {
                    for (name, value) in &device.variables {
                        row(cx).width_percent(100.).gap(10.) + |cx| {
                            badge_colored(cx, &format!("{{{name}}}"), Color::Selection, Color::Info);
                            text(cx, value).width(0.).grow(1.).ellipsis(true).font_size(12).color(Color::Muted);
                        };
                    }
                };
            });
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
        let today = self.catalog.settings.launch.logical_today();

        if !self.catalog.settings.launch.daily_stat {
            column(cx).width_percent(100.).height_percent(100.) + |cx| {
                statistics_header(cx, zh, dark);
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
        let range = self.stat_range;
        let mut date = self.stat_date.unwrap_or(today);
        let (start, end, bins) = period(date, range);
        let (current_start, _, _) = period(today, range);
        let is_current_period = start == current_start;
        let can_go_next = end <= today;

        let stats = self.stat_period.get_or_insert_with(|| StatisticsPeriod::build(&self.catalog.games, range, start, end, bins));
        if stats.key != (range, start) {
            *stats = StatisticsPeriod::build(&self.catalog.games, range, start, end, bins);
        }
        let StatisticsPeriod { daily, series, totals, maximum, total, .. } = stats;
        let (maximum, total) = (*maximum, *total);
        let games = &self.catalog.games;

        let mut edit_game = None;
        let allow_chart_hover = !self.modal.is_open();
        let hover = cx.state(|| None::<u32>);
        let previous_row_hover = *hover.read();
        let mut chart_hover = None;
        let mut row_hover = None;
        let bar_motion = Duration::from_millis(250);

        let period_prefix = match (is_current_period, range) {
            (true, 0) => tr(zh, "本周游玩", "This week"),
            (true, 1) => tr(zh, "本月游玩", "This month"),
            (true, _) => tr(zh, "今年游玩", "This year"),
            (false, 0) => tr(zh, "该周游玩", "Week total"),
            (false, 1) => tr(zh, "该月游玩", "Month total"),
            (false, _) => tr(zh, "该年游玩", "Year total"),
        };

        column(cx).width_percent(100.).height_percent(100.) + |cx| {
            statistics_header(cx, zh, dark);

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
                                if cx.viewport_size()[0] >= 800. {
                                    icon(cx, &icons::CLOCK).size(14., 14.).color(Color::Muted);
                                }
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
                                            let gap = if range == 1 { 3. } else { 8. };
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
                                                .gap(gap)
                                                .align(Align::End)
                                                .border_bottom(1., grid_color)
                                                + |cx| {
                                                    for (index, segments) in series.iter().enumerate() {
                                                        cx.keyed(index as u64, |cx| {
                                                            column(cx)
                                                                .width(0.)
                                                                .grow(1.)
                                                                .height_percent(100.)
                                                                .justify(Justify::End)
                                                                + |cx| {
                                                                    for (index, (game_index, seconds, color)) in
                                                                        segments.iter().enumerate()
                                                                    {
                                                                        let game = &games[*game_index];
                                                                        cx.keyed(u64::from(game.id), |cx| {
                                                                            let percent =
                                                                                100. * *seconds as f32 / maximum as f32;
                                                                            let height = cx.animate("stats.bar-height", percent, bar_motion);
                                                                            let dimmed = previous_row_hover.is_some_and(|id| id != game.id);
                                                                            let label = format!("{} · {}", game.name, catalog::duration(*seconds as i64));
                                                                            let segment = column(cx)
                                                                                .width_percent(100.)
                                                                                .height_percent(height)
                                                                                .shrink(0.)
                                                                                .background(*color)
                                                                                // Tint a single fill without compositing every segment into a layer.
                                                                                .background_alpha(if dimmed { 0.2 } else { 1. })
                                                                                .transition(220)
                                                                                .aria_label(&label);
                                                                            let segment = if index == 0 {
                                                                                segment.radius_top(4.)
                                                                            } else {
                                                                                segment
                                                                            };
                                                                            segment + |cx| {
                                                                                if allow_chart_hover && cx.hovered_within() {
                                                                                    chart_hover = Some(game.id);
                                                                                }
                                                                            };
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
                                                .gap(gap)
                                                .align(Align::Center)
                                                + |cx| {
                                                    for index in 0..bins {
                                                        cx.keyed(index as u64, |cx| {
                                                            let label = bin_axis_label(
                                                                start,
                                                                range,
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

                                            if allow_chart_hover
                                                && let Some([left, top, right, bottom]) = cx.presentation_bounds()
                                                && cx.hovered_within()
                                                && let Some((x, y)) = cx.pointer_position()
                                            {
                                                let x = x as f32 - left;
                                                let y = y as f32 - top;
                                                let width = right - left;
                                                let height = bottom - top - 20.;
                                                if (0. ..width).contains(&x) && (0. ..height).contains(&y) {
                                                    let step = (width + gap) / bins as f32;
                                                    let index = (((x + gap / 2.) / step) as usize).min(bins - 1);
                                                    chart_tooltip(
                                                        cx, zh, dark, [x, y], [width, height],
                                                        &bin_tooltip_label(start, range, index, zh),
                                                        daily[index],
                                                        series[index].iter().map(|&(game_index, seconds, color)| {
                                                            let game = &games[game_index];
                                                            (game.id, game.name.as_str(), seconds, color, chart_hover == Some(game.id))
                                                        }),
                                                    );
                                                }
                                            }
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
                                    icon(cx, &icons::GAMEPAD_2).size(16., 16.).color(Color::Muted);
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
                                if totals.is_empty() {
                                    column(cx).width_percent(100.).padding_y(24.).align(Align::Center) + |cx| {
                                        text(cx, tr(zh, "此时间段没有游玩记录", "No playtime for this period"))
                                            .color(Color::Muted)
                                            .font_size(13);
                                    };
                                } else {
                                    let reveal = settled_chart_hover(cx, (range, start), chart_hover)
                                        .and_then(|id| totals.iter().position(|(game, _)| games[*game].id == id));
                                    virtual_list(cx, totals.len(), 56.)
                                        .width_percent(100.)
                                        .fill()
                                        .reveal(reveal)
                                        .rows(
                                            |index| u64::from(games[totals[index].0].id),
                                            |cx, index| {
                                                let (game, seconds) = totals[index];
                                                let game = &games[game];
                                                let color = game_color(game);
                                                let ratio = (100. * seconds as f32 / longest as f32).max(2.);
                                                let highlighted = chart_hover == Some(game.id);
                                                let dimmed = chart_hover.is_some() && !highlighted;
                                                let hover_bg =
                                                    Color::Literal(if dark { 0x1f2937 } else { 0xf1f5f9 });
                                                row(cx)
                                                    .width_percent(100.)
                                                    .height(52.)
                                                    .padding_x(8.)
                                                    .padding_y(6.)
                                                    .radius(8.)
                                                    .gap(12.)
                                                    .align(Align::Center)
                                                    .background(hover_bg)
                                                    .background_alpha(if highlighted || previous_row_hover == Some(game.id) { 1. } else { 0. })
                                                    .opacity(if dimmed { 0.4 } else { 1. })
                                                    .transition(140)
                                                    + |cx| {
                                                        if cx.hovered_within() {
                                                            row_hover = Some(game.id);
                                                        }
                                                        // 36x36 rounded cover thumbnail
                                                        column(cx)
                                                            .square(36.)
                                                            .radius(6.)
                                                            .clip(true)
                                                            .shrink(0.)
                                                            + |cx| {
                                                                if cx.in_view(0., [0.; 4]) {
                                                                    library::cover(cx, game, &mut self.cover_cache, 36., 36.);
                                                                }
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
                                                                    let width = cx.animate("stats.row-width", ratio, bar_motion);
                                                                    column(cx)
                                                                        .width_percent(width)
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
                                            },
                                        );
                                }
                            };
                    };
                };
        };
        hover.set(row_hover);
        if let Some(id) = edit_game {
            self.open_daily_stats(id, date);
        }
    }
}

#[component]
fn settled_chart_hover(
    cx: &mut UiContext,
    period: (usize, NaiveDate),
    chart_hover: Option<u32>,
) -> Option<u32> {
    // Avoid scrolling and decoding covers for every segment swept by the pointer.
    let target = chart_hover.map(|id| (period, id));
    let state = cx.state(|| (None, None));
    let (previous, mut deadline) = *state.read();
    let now = cx.now();
    if target != previous {
        deadline = target.map(|_| now + Duration::from_millis(80));
        state.set((target, deadline));
    }
    let deadline = deadline?;
    if now < deadline {
        cx.request_rebuild_at(deadline);
        return None;
    }
    state.set((target, None));
    chart_hover
}

#[component]
pub(super) fn section_card(
    cx: &mut UiContext,
    dark: bool,
    title: &str,
    content: impl FnOnce(&mut UiContext),
) {
    column(cx).width_percent(100.).shrink(0.).gap(8.)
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

pub(super) struct DeviceEditor {
    name: String,
    variables: Vec<(String, String)>,
    original_name: String,
    original_variables: Vec<(String, String)>,
    error: Option<String>,
}

impl DeviceEditor {
    pub(super) fn is_dirty(&self) -> bool {
        self.original_name != self.name || self.original_variables != self.variables
    }

    fn load() -> Self {
        let config = galgame_core::db::CONFIG.lock();
        let device = config.get_device();
        let name = device.map(|device| device.name.clone()).unwrap_or_default();
        let variables: Vec<_> = device
            .into_iter()
            .flat_map(|device| &device.variables)
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        Self {
            original_name: name.clone(),
            original_variables: variables.clone(),
            name,
            variables,
            error: None,
        }
    }
}

pub(super) struct StatisticsPeriod {
    key: (usize, NaiveDate),
    daily: Vec<u64>,
    series: Vec<Vec<(usize, u64, Color)>>,
    totals: Vec<(usize, u64)>,
    maximum: u64,
    total: u64,
}

impl StatisticsPeriod {
    fn build(games: &[Game], range: usize, start: NaiveDate, end: NaiveDate, bins: usize) -> Self {
        let mut daily = vec![0_u64; bins];
        let mut series = vec![Vec::new(); bins];
        let mut totals = Vec::new();
        for (index, game) in games.iter().enumerate() {
            let mut total = 0_u64;
            let mut by_month = [0_u64; 12];
            for (key, seconds) in &game.daily_playtime {
                if let Ok(day) = key.parse::<NaiveDate>()
                    && (start..end).contains(&day)
                {
                    let bin = if range == 2 {
                        day.month0() as usize
                    } else {
                        (day - start).num_days() as usize
                    };
                    let seconds = u64::from(*seconds);
                    daily[bin] += seconds;
                    if range == 2 {
                        by_month[bin] += seconds;
                    } else if seconds != 0 {
                        series[bin].push((index, seconds, game_color(game)));
                    }
                    total += seconds;
                }
            }
            if total > 0 {
                if range == 2 {
                    let color = game_color(game);
                    for (month, seconds) in by_month.into_iter().enumerate() {
                        if seconds != 0 {
                            series[month].push((index, seconds, color));
                        }
                    }
                }
                totals.push((index, total));
            }
        }
        totals.sort_by_key(|(_, total)| std::cmp::Reverse(*total));

        let maximum = daily.iter().copied().max().unwrap_or(0).max(3600);
        let total = daily.iter().sum();
        Self {
            key: (range, start),
            daily,
            series,
            totals,
            maximum,
            total,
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
    if dark { Color::Literal(0x111827) } else { Color::Literal(0xffffff) }
}

#[component]
fn statistics_header(cx: &mut UiContext, zh: bool, dark: bool) {
    row(cx)
        .width_percent(100.)
        .padding_x(20.)
        .padding_y(14.)
        .gap(10.)
        .align(Align::Center)
        .background(chart_background(dark))
        .border_bottom(1., subtle_border(dark))
        + |cx| {
            icon(cx, &icons::CHART_NO_AXES_COLUMN)
                .size(22., 22.)
                .color(Color::Info);
            text(cx, tr(zh, "统计", "Statistics"))
                .font_size(24)
                .weight(700);
        };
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
#[rustfmt::skip]
fn chart_tooltip<'a>(
    cx: &mut UiContext,
    zh: bool,
    dark: bool,
    pointer: [f32; 2],
    plot_size: [f32; 2],
    title: &str,
    total: u64,
    entries: impl Iterator<Item = (u32, &'a str, u64, Color, bool)>,
) {
    let [x, y] = pointer;
    let [plot_width, plot_height] = plot_size;
    let mut entries: Vec<_> = entries.collect();
    // Always show the hovered segment, even in bins with many games.
    entries.sort_by_key(|&(_, _, seconds, _, active)| (!active, std::cmp::Reverse(seconds)));
    let max_rows = (((plot_height - 66.) / 21.) as usize).clamp(1, 6);
    let hidden = entries.len().saturating_sub(max_rows);
    entries.truncate(max_rows);
    let width = (plot_width / 2. - 12.).min(350.);
    let height = 44. + 21. * (entries.len() + usize::from(hidden > 0)) as f32;
    let left = if x < plot_width / 2. { x + 12. } else { x - 12. - width };
    // Keep the backdrop filter on the single visible tooltip.
    let reduce_transparency = cx.display_preferences().reduce_transparency;
    column(cx)
        .position(Position::Absolute)
        .inset_left(left)
        .inset_top((y - height / 2.).clamp(0., (plot_height - height).max(0.)))
        .width(width)
        .padding(8.)
        .radius(8.)
        .background(card_surface(dark))
        .background_alpha(if reduce_transparency { 1. } else { 0.78 })
        .backdrop_blur(if reduce_transparency { 0. } else { 6. })
        .border(1., subtle_border(dark))
        .elevation(Elevation::SUBTLE)
        + |cx| {
            row(cx).width_percent(100.).align(Align::Center).gap(6.).height(26.) + |cx| {
                text(cx, title).width(0.).grow(1.).font_size(12).weight(650).ellipsis(true);
                text(cx, tr(zh, "总计", "Total")).font_size(11).color(Color::Muted).no_wrap();
                text(cx, catalog::duration(total as i64)).font_size(12).weight(650).tabular_nums(true).no_wrap();
            };
            for (id, name, seconds, color, active) in entries {
                cx.keyed(u64::from(id), |cx| {
                    let item = row(cx).width_percent(100.).align(Align::Center).gap(6.).height(21.).padding_x(3.);
                    let item = if active { item.radius(4.).background(subtle_surface(dark)) } else { item };
                    item + |cx| {
                        column(cx).width(7.).height(7.).shrink(0.).radius(4.).background(color).end();
                        text(cx, name).width(0.).grow(1.).ellipsis(true).font_size(12).weight(if active { 700 } else { 400 });
                        text(cx, catalog::duration(seconds as i64)).font_size(11).tabular_nums(true).no_wrap();
                    };
                });
            }
            if hidden > 0 {
                text(cx, if zh { format!("另有 {hidden} 款游戏") } else { format!("{hidden} more games") })
                    .height(21.).font_size(11).color(Color::Muted).no_wrap();
            }
        };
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
