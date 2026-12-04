use super::{pages::setting_row, *};
use galgame_core::archive::ArchiveAlgo;

impl Manager {
    #[component]
    #[rustfmt::skip]
    pub(super) fn sync_options(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let dark = self.dark;
        let Some(_) = self.backend else { return };
        let (interval, io, non_io) = {
            let config = galgame_core::db::CONFIG.lock();
            let settings = &config.settings;
            (
                settings.auto_sync_interval,
                settings.sync_io_timeout_secs,
                settings.sync_non_io_timeout_secs,
            )
        };
        let mut next_interval = None;
        setting_row(
            cx,
            dark,
            tr(zh, "自动上传间隔（秒）", "Auto-upload interval (seconds)"),
            Some(tr(zh, "设为 0 表示关闭自动上传", "Set to 0 to disable auto-upload")),
            false,
            |cx| {
                next_interval = compact_number(
                    cx,
                    tr(zh, "自动上传间隔", "Auto-upload interval"),
                    interval,
                    0,
                    u32::MAX,
                );
            },
        );
        if let Some(interval) = next_interval {
            self.setting("autoSyncInterval", interval.into());
        }

        let mut next_io = None;
        setting_row(
            cx,
            dark,
            tr(zh, "传输超时（秒）", "Transfer timeout (seconds)"),
            Some(tr(zh, "上传或下载大文件时的 I/O 超时时间", "I/O timeout for uploading or downloading archives")),
            false,
            |cx| {
                next_io = compact_number(
                    cx,
                    tr(zh, "传输超时", "Transfer timeout"),
                    io,
                    1,
                    u32::MAX,
                );
            },
        );
        if let Some(io) = next_io {
            self.setting("syncIoTimeoutSecs", io.into());
            galgame_core::bindings::clean_current_operator();
        }

        let mut next_non_io = None;
        setting_row(
            cx,
            dark,
            tr(zh, "连接超时（秒）", "Connection timeout (seconds)"),
            Some(tr(zh, "建立远端连接和列出目录的超时时间", "Timeout for connecting and listing remote entries")),
            false,
            |cx| {
                next_non_io = compact_number(
                    cx,
                    tr(zh, "连接超时", "Connection timeout"),
                    non_io,
                    1,
                    u32::MAX,
                );
            },
        );
        if let Some(non_io) = next_non_io {
            self.setting("syncNonIoTimeoutSecs", non_io.into());
            galgame_core::bindings::clean_current_operator();
        }
    }

    #[component]
    #[rustfmt::skip]
    pub(super) fn game_options(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let dark = self.dark;
        let Some(_) = self.backend else { return };
        let (day_start, mut archive) = {
            let config = galgame_core::db::CONFIG.lock();
            (
                config.settings.launch.day_start,
                config.settings.archive.clone(),
            )
        };
        let mut algorithm = usize::from(matches!(archive.algorithm, ArchiveAlgo::Tar));
        let mut algorithm_changed = false;
        setting_row(
            cx,
            dark,
            tr(zh, "存档压缩格式", "Backup compression"),
            Some(tr(zh, "SquashFS 压缩率更高，TAR 打包速度更快", "SquashFS offers smaller archives; TAR is faster")),
            false,
            |cx| {
                algorithm_changed = segmented(cx, &mut algorithm, &["SquashFS (Zstd)", "TAR"]);
            },
        );

        let old_level = u32::from(archive.level);
        let mut level = None;
        if algorithm == 0 {
            setting_row(
                cx,
                dark,
                tr(zh, "Zstd 压缩级别", "Zstd compression level"),
                Some(tr(zh, "范围 1–22，数值越大体积越小但耗时更长", "Range 1–22; higher values compress smaller but slower")),
                false,
                |cx| {
                    level = compact_number(
                        cx,
                        tr(zh, "压缩级别", "Compression level"),
                        old_level,
                        1,
                        22,
                    );
                },
            );
        }
        if (algorithm_changed || level.is_some())
            && let Some(backend) = &self.backend
        {
            archive.algorithm =
                if algorithm == 0 { ArchiveAlgo::SquashfsZstd } else { ArchiveAlgo::Tar };
            archive.level =
                if algorithm == 0 { level.unwrap_or(old_level.clamp(1, 22)) as u8 } else { 0 };
            if let Err(error) = backend.patch(serde_json::json!({"settings": {"archive": archive}})) {
                self.notify_error(error.to_string());
            }
        }

        let mut next_minute = None;
        setting_row(
            cx,
            dark,
            tr(zh, "统计日开始时间（分钟）", "Statistics day starts (minutes)"),
            Some(tr(zh, "午夜后的偏移分钟数（如 240 表示凌晨 4:00 换日）", "Minutes after midnight when a new stat day begins (e.g. 240 = 04:00)")),
            false,
            |cx| {
                next_minute = compact_number(
                    cx,
                    tr(zh, "统计日开始时间", "Statistics day starts"),
                    day_start / 60,
                    0,
                    1439,
                );
            },
        );
        if let Some(minute) = next_minute {
            self.field("settings", "launch", "dayStart", (minute * 60).into());
        }

        let mut open_clear = false;
        setting_row(
            cx,
            dark,
            tr(zh, "清除每日统计", "Clear daily statistics"),
            Some(tr(zh, "清空所有游戏的每日记录，累计游玩时长会被保留", "Clear all daily entries while keeping total playtime")),
            true,
            |cx| {
                open_clear = icon_text_button(
                    cx,
                    &icons::TRASH,
                    tr(zh, "清除数据", "Clear"),
                    ButtonTone::Danger,
                    false,
                );
            },
        );
        if open_clear {
            self.dialog = dialogs::Dialog::ClearDailyStats;
            self.modal.open();
        }
    }
}

#[component]
fn compact_number(
    cx: &mut UiContext,
    label: &str,
    current: u32,
    min: u32,
    max: u32,
) -> Option<u32> {
    let mut value = f64::from(current);
    number_input(cx, label, &mut value, f64::from(min), f64::from(max), 1.).then_some(value as u32)
}
