use std::cell::RefCell;

use galgame_core::{
    error::{Error, Result},
    plugin::{PluginInstance, PluginMetadatas, config::*},
};

use super::*;

macro_rules! plugin_kinds {
    ($($kind:ident, $field:ident, $key:literal, $zh:literal, $en:literal;)+) => {
        #[derive(Clone, Copy, PartialEq, Eq)]
        pub(super) enum PluginKind { $($kind,)+ }
        impl PluginKind {
            pub(super) const ALL: &'static [Self] = &[$(Self::$kind,)+];
            fn from_instance(instance: &PluginInstance) -> Self {
                match instance { $(PluginInstance::$kind { .. } => Self::$kind,)+ }
            }
            pub(super) fn key(self) -> &'static str {
                match self { $(Self::$kind => $key,)+ }
            }
            pub(super) fn name(self, zh: bool) -> &'static str {
                match self { $(Self::$kind => tr(zh, $zh, $en),)+ }
            }
            pub(super) fn default_instance(self, metas: &PluginMetadatas) -> PluginInstance {
                match self {
                    $(Self::$kind => PluginInstance::$kind { config: metas.$field.config_defaults.clone() },)+
                }
            }
        }
        fn config_value(instance: &PluginInstance) -> Result<serde_json::Value> {
            Ok(match instance {
                $(PluginInstance::$kind { config } => serde_json::to_value(config)?,)+
            })
        }
    }
}

plugin_kinds! {
    Execute, execute, "execute", "执行外部命令", "Run command";
    AutoUpload, auto_upload, "autoUpload", "自动上传存档", "Auto upload saves";
    GameWrapper, game_wrapper, "gameWrapper", "游戏启动包装", "Game wrapper";
    LocaleEmulator, locale_emulator, "localeEmulator", "Locale Emulator", "Locale Emulator";
    Translator, translator, "translator", "翻译工具", "Translator";
    VoiceSpeedup, voice_speedup, "voiceSpeedup", "SPEED UP", "SPEED UP";
    VoiceZerointerrupt, voice_zerointerrupt, "voiceZerointerrupt", "ZeroInterrupt", "ZeroInterrupt";
    Wine, wine, "wine", "Wine", "Wine";
}

impl PluginKind {
    pub(super) fn available(self) -> bool {
        match self {
            Self::LocaleEmulator | Self::VoiceZerointerrupt => cfg!(windows),
            Self::VoiceSpeedup => cfg!(any(windows, target_os = "linux")),
            Self::Wine => cfg!(target_os = "linux"),
            _ => true,
        }
    }
}

pub(super) struct PluginDraft {
    instance: PluginInstance,
    env: Vec<(String, String)>,
    dlls: Vec<(String, DllOverride)>,
}

impl PluginDraft {
    pub(super) fn new(instance: PluginInstance) -> Self {
        let mut env: Vec<_> = match &instance {
            PluginInstance::Execute { config } => Some(&config.env),
            PluginInstance::GameWrapper { config } => Some(&config.env),
            PluginInstance::Wine { config } => Some(&config.extra_env),
            _ => None,
        }
        .into_iter()
        .flatten()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
        env.sort_unstable();
        let dlls = match &instance {
            PluginInstance::Wine { config } => config
                .dll_overrides
                .iter()
                .map(|(key, value)| (key.clone(), *value))
                .collect(),
            _ => Vec::new(),
        };
        Self {
            instance,
            env,
            dlls,
        }
    }

    pub(super) fn kind(&self) -> PluginKind {
        PluginKind::from_instance(&self.instance)
    }

    pub(super) fn finish(&self, zh: bool) -> Result<PluginInstance> {
        let mut instance = self.instance.clone();
        match &mut instance {
            PluginInstance::Execute { config } => config.env = collect_pairs(&self.env, zh)?,
            PluginInstance::GameWrapper { config } => config.env = collect_pairs(&self.env, zh)?,
            PluginInstance::Wine { config } => {
                config.extra_env = collect_pairs(&self.env, zh)?;
                config.dll_overrides = collect_pairs(&self.dlls, zh)?;
            },
            _ => {},
        }
        Ok(instance)
    }

    pub(super) fn value(&self, zh: bool) -> Result<serde_json::Value> {
        config_value(&self.finish(zh)?)
    }

    #[component]
    #[rustfmt::skip]
    pub(super) fn show(&mut self, cx: &mut UiContext, zh: bool) {
        match &mut self.instance {
            PluginInstance::Execute { config } => {
                form_pair(cx, |cx| {
                    dropdown(cx, tr(zh, "执行时机", "Run when"), &mut config.on, &[
                        (ExecutePhase::BeforeGameStart, tr(zh, "游戏启动前", "Before launch")),
                        (ExecutePhase::AfterGameStart, tr(zh, "游戏启动后", "After launch")),
                        (ExecutePhase::GameExit, tr(zh, "游戏退出后", "After exit")),
                    ]);
                }, |cx| {
                    label_input(cx, tr(zh, "工作目录", "Working directory"), &mut config.current_dir);
                });
                label_input(cx, tr(zh, "命令", "Command"), &mut config.cmd);
                form_pair(cx, |cx| {
                    let label = tr(zh, "插入游戏路径（{}）", "Insert game path ({})");
                    text(cx, label).font_size(12);
                    switch(cx, label, &mut config.pass_exe_path);
                }, |cx| exit_signal(cx, &mut config.exit_signal, zh));
                environment(cx, &mut self.env, zh);
            },
            PluginInstance::AutoUpload { config } => {
                let label = tr(zh, "保留备份数量（0 为不限）", "Backups to keep (0 for unlimited)");
                text(cx, label).font_size(12);
                let mut count = f64::from(config.max_kept);
                if number_input(cx, label, &mut count, 0., f64::from(u32::MAX), 1.) {
                    config.max_kept = count as u32;
                }
                dropdown(cx, tr(zh, "清理范围", "Retention applies to"), &mut config.retention_scope, &[
                    (RetentionScope::Both, tr(zh, "本地和远端", "Local and remote")),
                    (RetentionScope::Local, tr(zh, "本地", "Local")),
                    (RetentionScope::Remote, tr(zh, "远端", "Remote")),
                ]);
            },
            PluginInstance::GameWrapper { config } => {
                label_input(cx, tr(zh, "启动命令（{} 为游戏路径）", "Launch command ({} is the game path)"), &mut config.cmd);
                label_input(cx, tr(zh, "工作目录", "Working directory"), &mut config.current_dir);
                environment(cx, &mut self.env, zh);
            },
            PluginInstance::LocaleEmulator { config } => {
                label_input(cx, tr(zh, "启动命令（{} 为游戏路径）", "Launch command ({} is the game path)"), &mut config.cmd);
            },
            PluginInstance::Translator { config } => {
                label_input(cx, tr(zh, "命令", "Command"), &mut config.cmd);
                label_input(cx, tr(zh, "工作目录", "Working directory"), &mut config.current_dir);
                exit_signal(cx, &mut config.exit_signal, zh);
            },
            PluginInstance::VoiceSpeedup { config } => {
                let label = tr(zh, "播放倍率", "Playback speed");
                text(cx, label).font_size(12);
                let mut speed = f64::from(config.speed);
                if number_input(cx, label, &mut speed, 1., 2., 0.1) {
                    config.speed = speed as f32;
                }
                dropdown(cx, tr(zh, "音频接口", "Audio API"), &mut config.provider, &[
                    (SpeedupProvider::MMDevAPI, "MMDevAPI"),
                    (SpeedupProvider::DSound, "DirectSound"),
                ]);
                architecture(cx, &mut config.arch, zh);
            },
            PluginInstance::VoiceZerointerrupt { config } => architecture(cx, &mut config.arch, zh),
            PluginInstance::Wine { config } => {
                label_input(cx, tr(zh, "Wine 前缀", "Wine prefix"), &mut config.prefix);
                dropdown(cx, tr(zh, "架构", "Architecture"), &mut config.arch, &[
                    (WineArch::Win64, "win64"),
                    (WineArch::Win32, "win32"),
                ]);
                label_input(cx, tr(zh, "区域设置", "Locale"), &mut config.locale);
                switch(cx, "ESync", &mut config.esync);
                switch(cx, "FSync", &mut config.fsync);
                switch(cx, tr(zh, "退出后关闭 wineserver", "Stop wineserver after exit"), &mut config.kill_wineserver_on_exit);
                pairs_editor(cx, &mut self.dlls, zh, tr(zh, "DLL 覆盖", "DLL overrides"), tr(zh, "添加 DLL", "Add DLL"), tr(zh, "DLL 名称", "DLL name"), None, |cx, value| {
                    choice(cx, tr(zh, "加载方式", "Load order"), value, &[
                        (DllOverride::Native, tr(zh, "原生", "Native")),
                        (DllOverride::Builtin, tr(zh, "内置", "Builtin")),
                        (DllOverride::NativeBuiltin, tr(zh, "原生后内置", "Native, then builtin")),
                        (DllOverride::BuiltinNative, tr(zh, "内置后原生", "Builtin, then native")),
                        (DllOverride::Disabled, tr(zh, "禁用", "Disabled")),
                    ]);
                });
                environment(cx, &mut self.env, zh);
            },
        }
    }
}

pub(super) fn collect_pairs<T: Clone, M: FromIterator<(String, T)>>(
    rows: &[(String, T)],
    zh: bool,
) -> Result<M> {
    let mut names = std::collections::HashSet::new();
    rows.iter()
        .map(|(key, value)| {
            if key.trim().is_empty() || !names.insert(key.as_str()) {
                return Err(Error::Cloned(
                    tr(
                        zh,
                        "名称不能为空或重复",
                        "Names must be nonempty and unique",
                    )
                    .into(),
                ));
            }
            Ok((key.clone(), value.clone()))
        })
        .collect()
}

#[component]
fn form_pair(
    cx: &mut UiContext,
    first: impl FnOnce(&mut UiContext),
    second: impl FnOnce(&mut UiContext),
) {
    if cx.viewport_width() < 700. {
        column(cx).width_percent(100.).gap(6.).children(first);
        column(cx).width_percent(100.).gap(6.).children(second);
    } else {
        row(cx).width_percent(100.).align(Align::Start).gap(12.)
            + |cx| {
                column(cx).width(0.).grow(1.).gap(6.).children(first);
                column(cx).width(0.).grow(1.).gap(6.).children(second);
            };
    }
}

#[component]
fn label_input(cx: &mut UiContext, label: &str, value: &mut String) {
    text(cx, label).font_size(12);
    text_input_string(cx, label, value)
        .width_percent(100.)
        .height(CONTROL_H);
}

#[component]
fn exit_signal(cx: &mut UiContext, value: &mut ExitSignal, zh: bool) {
    dropdown(cx, tr(zh, "退出信号", "Exit signal"), value, &[
        (ExitSignal::None, tr(zh, "不发送", "Do nothing")),
        (ExitSignal::Sigterm, tr(zh, "终止进程", "Terminate")),
        (ExitSignal::Sigkill, tr(zh, "强制结束", "Kill")),
    ]);
}

#[component]
fn architecture(cx: &mut UiContext, value: &mut ArchPreference, zh: bool) {
    dropdown(cx, tr(zh, "架构", "Architecture"), value, &[
        (ArchPreference::Auto, tr(zh, "自动", "Auto")),
        (ArchPreference::X86, "x86"),
        (ArchPreference::X64, "x64"),
    ]);
}

#[component]
fn dropdown<T: Copy + PartialEq>(
    cx: &mut UiContext,
    label: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    text(cx, label).font_size(12);
    choice(cx, label, value, options);
}

#[component]
pub(super) fn choice<T: Copy + PartialEq>(
    cx: &mut UiContext,
    label: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    let popup = cx.state(|| RefCell::new(PopoverState::default()));
    let options: Vec<_> = options
        .iter()
        .enumerate()
        .map(|(index, (value, name))| SelectOption::new(index as u64, *value, *name))
        .collect();
    select(cx, &mut popup.read().borrow_mut(), label, value, &options).response();
}

#[component]
fn environment(cx: &mut UiContext, rows: &mut Vec<(String, String)>, zh: bool) {
    pairs_editor(
        cx,
        rows,
        zh,
        tr(zh, "环境变量", "Environment variables"),
        tr(zh, "添加变量", "Add variable"),
        tr(zh, "变量名", "Variable name"),
        None,
        |cx, value| {
            let label = tr(zh, "变量值", "Variable value");
            text_input_string(cx, label, value)
                .placeholder(label)
                .width_percent(100.)
                .height(CONTROL_H);
        },
    );
}

#[component]
#[rustfmt::skip]
pub(super) fn pairs_editor<T: Default>(cx: &mut UiContext, rows: &mut Vec<(String, T)>, zh: bool, title: &str, add_label: &str, key_label: &str, visible_rows: Option<usize>, mut editor: impl FnMut(&mut UiContext, &mut T)) {
    let mut added = None;
    row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
        text(cx, title).width(0.).grow(1.).font_size(12);
        if plain_button(cx, add_label, false) {
            added = Some(rows.len());
            rows.push((String::new(), T::default()));
        }
    };
    if rows.is_empty() {
        text(cx, tr(zh, "无", "None")).color(Color::Muted).font_size(12);
        return;
    }
    let mut remove = None;
    let rows_len = rows.len();
    let mut render_row = |cx: &mut UiContext, index: usize| {
        let (key, value) = &mut rows[index];
        row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
            text_input_string(cx, key_label, key).placeholder(key_label).width(115.).height(CONTROL_H);
            column(cx).width(0.).grow(1.) + |cx| editor(cx, value);
            if icon_text_button(cx, &icons::TRASH, tr(zh, "移除", "Remove"), ButtonTone::Danger, false) {
                remove = Some(index);
            }
        };
    };
    if let Some(visible_rows) = visible_rows {
        let stride = CONTROL_H + 8.;
        virtual_list(cx, rows_len, stride)
            .width_percent(100.)
            .height(visible_rows.min(rows_len) as f32 * stride)
            .reveal(added)
            .rows(|index| index as u64, render_row);
    } else {
        for index in 0..rows_len {
            cx.keyed(index as u64, |cx| render_row(cx, index));
        }
    }
    if let Some(index) = remove {
        rows.remove(index);
    }
}
