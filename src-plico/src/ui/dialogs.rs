use super::*;

#[derive(Default)]
pub(super) enum Dialog {
    #[default]
    None,
    Edit(Edit),
    Saves(u32),
}

#[derive(Default)]
pub(super) struct Edit {
    id: Option<u32>,
    name: String,
    exe: String,
    image: String,
    save_paths: String,
}

impl Manager {
    pub(super) fn open_editor(&mut self, id: Option<u32>) {
        let game = id.and_then(|id| self.catalog.games.iter().find(|game| game.id == id));
        self.dialog = Dialog::Edit(Edit {
            id,
            name: game.map(|g| g.name.clone()).unwrap_or_default(),
            exe: game
                .and_then(|g| g.excutable_path.clone())
                .unwrap_or_default(),
            image: game.and_then(|g| g.image_url.clone()).unwrap_or_default(),
            save_paths: game.map(|g| g.save_paths.join("\n")).unwrap_or_default(),
        });
        self.modal.open();
    }

    pub(super) fn open_saves(&mut self, id: u32) {
        self.dialog = Dialog::Saves(id);
        self.modal.open();
    }

    #[component]
    #[rustfmt::skip]
    pub(super) fn show_dialog(&mut self, cx: &mut UiContext) {
        let zh = self.chinese;
        let mut close = false;
        let mut save = false;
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
                                field(cx, tr(zh, "封面图片", "Cover image"), &mut edit.image);
                                field(cx, tr(zh, "启动路径", "Executable"), &mut edit.exe);
                                let label = tr(zh, "存档路径", "Save paths");
                                text(cx, label).font_size(12).weight(600);
                                text_area(cx, label, &mut edit.save_paths).width_percent(100.)
                                    .height(68.);
                            };
                        };
                        if let Some(game) = game {
                            text(
                                cx,
                                format!(
                                    "{}   {}",
                                    tr(zh, "游玩时长", "Playtime"),
                                    catalog::duration(game.use_time.0)
                                ),
                            ).font_size(12).color(Color::Muted);
                        }
                        row(cx).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
                            text(
                                cx,
                                tr(zh, "更改仅在本次预览中生效", "Changes apply to this preview only"),
                            ).width(0.).grow(1.).font_size(11).color(Color::Muted).ellipsis(true);
                            close |=
                                button(cx).text(tr(zh, "取消", "Cancel")).clicked();
                            save |= button(cx).text(tr(zh, "保存更改", "Save changes"))
                                .background(Color::Accent).color(Color::OnAccent)
                                .disabled(edit.name.trim().is_empty()).clicked();
                        };
                    };
                };
            },
            Dialog::Saves(id) => {
                let game = self.catalog.games.iter().find(|game| game.id == *id);
                modal(cx, &mut self.modal).width(width).title(tr(zh, "存档管理", "Manage saves")) + |cx| {
                    column(cx).width_percent(100.).min_height(210.).gap(12.) + |cx| {
                        if let Some(game) = game {
                            text(cx, &game.name).font_size(15).weight(700);
                            for (index, path) in game.save_paths.iter().enumerate() {
                                cx.keyed(index as u64, |cx| {
                                    row(cx).width_percent(100.).height(36.).gap(8.).align(Align::Center) + |cx| {
                                        icon(cx, &icons::FOLDER).size(16., 16.).color(Color::Info);
                                        text(cx, path).width(0.).grow(1.).ellipsis(true);
                                    };
                                });
                            }
                        }
                        text(cx, tr(zh, "存档列表尚未连接", "Archive list is not connected")).font_size(13).color(Color::Muted);
                    };
                };
            },
        }
        if save && let Dialog::Edit(edit) = std::mem::take(&mut self.dialog) {
            self.save_preview(edit);
            close = true;
        }
        if close {
            self.modal.close();
        }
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

#[component]
fn field(cx: &mut UiContext, label: &str, value: &mut String) {
    text(cx, label).font_size(12).weight(600);
    text_input_string(cx, label, value)
        .width_percent(100.)
        .height(34.);
}
