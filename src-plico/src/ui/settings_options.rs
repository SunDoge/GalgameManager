use super::*;
use galgame_core::archive::ArchiveAlgo;

impl Manager {
    #[component]
    #[rustfmt::skip]
    pub(super) fn sync_options(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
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
        if let Some(interval) = integer_setting(cx,
            tr(zh, "自动上传间隔（秒，0 表示关闭）", "Auto-upload interval (seconds, 0 to disable)"), interval, 0, u32::MAX) {
            self.setting("autoSyncInterval", interval.into());
        }
        if let Some(io) = integer_setting(cx, tr(zh, "传输超时（秒）", "Transfer timeout (seconds)"), io, 1, u32::MAX) {
            self.setting("syncIoTimeoutSecs", io.into());
            galgame_core::bindings::clean_current_operator();
        }
        if let Some(non_io) = integer_setting(cx, tr(zh, "连接超时（秒）", "Connection timeout (seconds)"), non_io, 1,
            u32::MAX) {
            self.setting("syncNonIoTimeoutSecs", non_io.into());
            galgame_core::bindings::clean_current_operator();
        }
    }

    #[component]
    #[rustfmt::skip]
    pub(super) fn game_options(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let Some(backend) = &self.backend else { return };
        let (day_start, mut archive) = {
            let config = galgame_core::db::CONFIG.lock();
            (
                config.settings.launch.day_start,
                config.settings.archive.clone(),
            )
        };
        text(cx, tr(zh, "存档压缩", "Backup compression")).font_size(13);
        let mut algorithm = usize::from(matches!(archive.algorithm, ArchiveAlgo::Tar));
        let algorithm_changed = segmented(cx, &mut algorithm, &["SquashFS (Zstd)", "TAR"]);
        let old_level = u32::from(archive.level);
        let level = (algorithm == 0).then(|| {
            integer_setting(cx, tr(zh, "压缩级别", "Compression level"), old_level, 1, 22)
        }).flatten();
        if algorithm_changed || level.is_some() {
            archive.algorithm =
                if algorithm == 0 { ArchiveAlgo::SquashfsZstd } else { ArchiveAlgo::Tar };
            archive.level =
                if algorithm == 0 { level.unwrap_or(old_level.clamp(1, 22)) as u8 } else { 0 };
            if let Err(error) = backend.patch(serde_json::json!({"settings": {"archive": archive}})) {
                self.status = Some(error.to_string());
            }
        }
        if let Some(minute) = integer_setting(cx,
            tr(zh, "统计日开始时间（午夜后的分钟数）", "Statistics day starts (minutes after midnight)"), day_start / 60, 0, 1439) {
            self.field("settings", "launch", "dayStart", (minute * 60).into());
        }
        if button(cx).text(tr(zh, "清除每日统计", "Clear daily statistics")).clicked() {
            self.dialog = dialogs::Dialog::ClearDailyStats;
            self.modal.open();
        }
    }
}

#[component]
fn integer_setting(
    cx: &mut UiContext,
    label: &str,
    current: u32,
    min: u32,
    max: u32,
) -> Option<u32> {
    text(cx, label).font_size(12);
    let mut value = f64::from(current);
    number_input(cx, label, &mut value, f64::from(min), f64::from(max), 1.).then_some(value as u32)
}
