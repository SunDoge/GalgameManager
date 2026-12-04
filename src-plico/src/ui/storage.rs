use super::*;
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
        if segmented(cx, &mut selected, &labels) {
            editor.draft.provider = [
                StorageProvider::None,
                StorageProvider::Local,
                StorageProvider::WebDav,
                StorageProvider::S3,
            ][selected];
        }
        match editor.draft.provider {
            StorageProvider::None => {},
            StorageProvider::Local => {
                input(cx, tr(zh, "存储目录", "Storage directory"), &mut editor.draft.local.path);
            },
            StorageProvider::WebDav => {
                input(cx, "Endpoint", &mut editor.draft.webdav.endpoint);
                input(cx, "Username", &mut editor.draft.webdav.username);
                text(cx, tr(zh, "密码", "Password")).font_size(12);
                text_input(cx, tr(zh, "密码", "Password"), &editor.password).width_percent(100.);
                input(cx, "Root path", &mut editor.draft.webdav.root_path);
            },
            StorageProvider::S3 => {
                let endpoint = editor.draft.s3.endpoint.get_or_insert_with(String::new);
                input(cx, "Endpoint", endpoint);
                if endpoint.is_empty() {
                    editor.draft.s3.endpoint = None;
                }
                input(cx, "Region", &mut editor.draft.s3.region);
                input(cx, "Bucket", &mut editor.draft.s3.bucket);
                input(cx, "Access key", &mut editor.draft.s3.access_key);
                text(cx, "Secret key").font_size(12);
                text_input(cx, "Secret key", &editor.secret_key).width_percent(100.);
            },
        }
        row(cx).width_percent(100.).gap(6.).align(Align::Center) + |cx| {
            if button(cx).text(tr(zh, "保存存储设置", "Save storage settings")).clicked() {
                match backend.patch(serde_json::json!({ "settings": { "storage": editor.settings() } }))
                {
                    Ok(()) => {
                        galgame_core::bindings::clean_current_operator();
                        self.catalog.settings.storage.provider =
                            catalog::StorageProvider::from_selection(selected);
                        self.status =
                            Some(tr(zh, "已保存存储设置", "Storage settings saved").into());
                    },
                    Err(error) => self.status = Some(error.to_string()),
                }
            }
            if button(cx).text(tr(zh, "测试连接", "Test connection")).disabled(selected == 0).clicked() {
                backend.test_storage(editor.settings());
            }
        };
        if self.catalog.settings.storage.provider.selection() != 0 {
            row(cx).width_percent(100.).gap(6.).align(Align::Center) + |cx| {
                if button(cx).text(tr(zh, "上传配置", "Upload configuration")).clicked() {
                    backend.sync_config(true, true);
                }
                if button(cx).text(tr(zh, "拉取配置", "Pull configuration")).clicked() {
                    backend.sync_config(false, true);
                }
                if button(cx).text(tr(zh, "强制上传", "Force upload")).clicked() {
                    self.dialog = dialogs::Dialog::ForceSync { upload: true };
                    self.modal.open();
                }
                if button(cx).text(tr(zh, "强制拉取", "Force pull")).clicked() {
                    self.dialog = dialogs::Dialog::ForceSync { upload: false };
                    self.modal.open();
                }
            };
        }
    }
}

#[component]
fn input(cx: &mut UiContext, label: &str, value: &mut String) {
    text(cx, label).font_size(12);
    text_input_string(cx, label, value).width_percent(100.);
}
