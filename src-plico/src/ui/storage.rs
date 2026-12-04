use super::{pages::setting_row, *};
use galgame_core::db::settings::{StorageConfig, StorageProvider};
use plico::TextBuffer;

pub(super) struct StorageEditor {
    draft: StorageConfig,
    password: TextBuffer,
    secret_key: TextBuffer,
}

impl StorageEditor {
    pub(super) fn new(draft: StorageConfig) -> Self {
        let password = TextBuffer::secret();
        let secret_key = TextBuffer::secret();
        password.set(draft.webdav.password.clone().unwrap_or_default().into());
        secret_key.set(draft.s3.secret_key.clone().into());
        Self {
            draft,
            password,
            secret_key,
        }
    }

    fn settings(&self) -> StorageConfig {
        let mut draft = self.draft.clone();
        draft.webdav.password = self
            .password
            .with_value(|value| (!value.is_empty()).then(|| value.to_owned()));
        draft.s3.secret_key = self.secret_key.with_value(str::to_owned);
        draft.clean_current_operator();
        draft
    }
}

impl Manager {
    #[component]
    #[rustfmt::skip]
    pub(super) fn storage_editor(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let dark = self.dark;
        let (Some(editor), Some(backend)) = (&mut self.storage_editor, &self.backend) else {
            return;
        };
        let labels = if zh { ["未设置", "本地", "WebDAV", "S3"] } else { ["None", "Local", "WebDAV", "S3"] };
        let mut selected = match editor.draft.provider {
            StorageProvider::None => 0,
            StorageProvider::Local => 1,
            StorageProvider::WebDav => 2,
            StorageProvider::S3 => 3,
        };
        setting_row(
            cx,
            dark,
            tr(zh, "存储后端", "Storage provider"),
            Some(tr(
                zh,
                "用于跨设备同步配置和游戏存档",
                "Backend used to sync configuration and game saves across devices",
            )),
            false,
            |cx| {
                if segmented(cx, &mut selected, &labels) {
                    editor.draft.provider = [
                        StorageProvider::None,
                        StorageProvider::Local,
                        StorageProvider::WebDav,
                        StorageProvider::S3,
                    ][selected];
                }
            },
        );

        let mut save_clicked = false;
        let mut test_clicked = false;
        let mut sync_action = None;

        if !matches!(editor.draft.provider, StorageProvider::None) {
            column(cx)
                .width_percent(100.)
                .padding_x(16.)
                .padding_y(12.)
                .gap(10.)
                .background(subtle_surface(dark))
                .border_bottom(1., subtle_border(dark))
                + |cx| {
                    match editor.draft.provider {
                        StorageProvider::None => {},
                        StorageProvider::Local => {
                            storage_input(cx, tr(zh, "存储目录", "Storage directory"), &mut editor.draft.local.path);
                        },
                        StorageProvider::WebDav => {
                            storage_input(cx, "Endpoint", &mut editor.draft.webdav.endpoint);
                            storage_input(cx, "Username", &mut editor.draft.webdav.username);
                            column(cx).width_percent(100.).gap(4.) + |cx| {
                                text(cx, tr(zh, "密码", "Password")).font_size(12).weight(550);
                                text_input(cx, tr(zh, "密码", "Password"), &editor.password).width_percent(100.);
                            };
                            storage_input(cx, "Root path", &mut editor.draft.webdav.root_path);
                        },
                        StorageProvider::S3 => {
                            let endpoint = editor.draft.s3.endpoint.get_or_insert_with(String::new);
                            storage_input(cx, "Endpoint", endpoint);
                            if endpoint.is_empty() {
                                editor.draft.s3.endpoint = None;
                            }
                            storage_input(cx, "Region", &mut editor.draft.s3.region);
                            storage_input(cx, "Bucket", &mut editor.draft.s3.bucket);
                            storage_input(cx, "Access key", &mut editor.draft.s3.access_key);
                            column(cx).width_percent(100.).gap(4.) + |cx| {
                                text(cx, "Secret key").font_size(12).weight(550);
                                text_input(cx, "Secret key", &editor.secret_key).width_percent(100.);
                            };
                        },
                    }
                    row(cx).width_percent(100.).gap(8.).align(Align::Center).justify(Justify::End) + |cx| {
                        test_clicked = icon_text_button(
                            cx,
                            &icons::ACTIVITY,
                            tr(zh, "测试连接", "Test connection"),
                            ButtonTone::Default,
                            selected == 0,
                        );
                        save_clicked = icon_text_button(
                            cx,
                            &icons::SAVE,
                            tr(zh, "保存存储设置", "Save storage"),
                            ButtonTone::Primary,
                            false,
                        );
                    };
                };
        } else {
            setting_row(
                cx,
                dark,
                tr(zh, "保存存储设置", "Save storage provider"),
                Some(tr(zh, "禁用远端存储同步", "Disable remote storage sync")),
                false,
                |cx| {
                    save_clicked = icon_text_button(
                        cx,
                        &icons::SAVE,
                        tr(zh, "应用更改", "Apply"),
                        ButtonTone::Default,
                        false,
                    );
                },
            );
        }

        if self.catalog.settings.storage.provider.selection() != 0 {
            setting_row(
                cx,
                dark,
                tr(zh, "手动配置同步", "Manual configuration sync"),
                Some(tr(
                    zh,
                    "默认检查冲突；强制操作将直接覆盖目标配置",
                    "Checks conflicts by default; force actions overwrite without merge",
                )),
                false,
                |cx| {
                    if icon_text_button(cx, &icons::UPLOAD, tr(zh, "上传", "Upload"), ButtonTone::Default, false) {
                        sync_action = Some((true, true));
                    }
                    if icon_text_button(cx, &icons::DOWNLOAD, tr(zh, "拉取", "Pull"), ButtonTone::Default, false) {
                        sync_action = Some((false, true));
                    }
                    if icon_text_button(cx, &icons::UPLOAD, tr(zh, "强制上传", "Force upload"), ButtonTone::Danger, false) {
                        sync_action = Some((true, false));
                    }
                    if icon_text_button(cx, &icons::DOWNLOAD, tr(zh, "强制拉取", "Force pull"), ButtonTone::Danger, false) {
                        sync_action = Some((false, false));
                    }
                },
            );
        }

        let settings_snapshot = (save_clicked || test_clicked).then(|| editor.settings());
        if let Some(settings) = settings_snapshot {
            if save_clicked {
                match backend.patch(serde_json::json!({ "settings": { "storage": settings } })) {
                    Ok(()) => {
                        galgame_core::bindings::clean_current_operator();
                        self.catalog.settings.storage.provider =
                            catalog::StorageProvider::from_selection(selected);
                        self.notify_success(tr(zh, "已保存存储设置", "Storage settings saved"));
                    },
                    Err(error) => self.notify_error(error.to_string()),
                }
            } else if test_clicked {
                backend.test_storage(settings);
            }
        }

        if let Some((upload, safe)) = sync_action {
            if safe {
                if let Some(backend) = &self.backend {
                    backend.sync_config(upload, true);
                }
            } else {
                self.dialog = dialogs::Dialog::ForceSync { upload };
                self.modal.open();
            }
        }
    }
}

#[component]
fn storage_input(cx: &mut UiContext, label: &str, value: &mut String) {
    column(cx).width_percent(100.).gap(4.)
        + |cx| {
            text(cx, label).font_size(12).weight(550);
            text_input_string(cx, label, value).width_percent(100.);
        };
}
