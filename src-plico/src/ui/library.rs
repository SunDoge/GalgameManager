use super::*;

const MIN_CARD: f32 = 176.;
const CARD_HEIGHT: f32 = 290.;
const GAP: f32 = 24.;

#[derive(Clone, Copy)]
enum Action {
    Edit(u32),
    Launch(u32),
    Backup(u32),
    Saves(u32),
    Add,
}

impl Manager {
    #[component]
    #[rustfmt::skip]
    pub(super) fn games(&mut self, cx: &mut UiContext) {
        let chinese = self.chinese;
        let [width, viewport] = cx.viewport_size();
        let available = (width - sidebar_width(width) - 32.).max(1.);
        let games = &self.catalog.games;
        let mut order: Vec<_> = (0..games.len()).collect();
        match self.sort {
            1 => order.sort_by(|&a, &b| games[a].name.cmp(&games[b].name)),
            2 => order.sort_by(|&a, &b| games[b].last_played_time.cmp(&games[a].last_played_time)),
            3 => order.sort_by_key(|&index| std::cmp::Reverse(games[index].use_time)),
            _ => {},
        }
        let title = tr(chinese, "游戏列表", "Game library");
        let sorts = if chinese { ["默认", "名称", "最近", "时长"] } else { ["Default", "Name", "Recent", "Time"] };
        let footer = if self.status.is_some() { 32. } else { 0. };
        let mut action = None;
        let mut steam = false;
        column(cx).width_percent(100.).height_percent(100.).padding(16.).gap(16.) + |cx| {
            row(cx).height(28.).width_percent(100.).align(Align::Center).gap(8.) + |cx| {
                text(cx, title).width(0.).grow(1.).font_size(24).weight(700).ellipsis(true);
                if cfg!(windows) && self.backend.is_some() {
                    steam = button(cx).text(tr(chinese, "导入 Steam", "Import Steam")).clicked();
                }
                segmented(cx, &mut self.sort, &sorts);
            };
            let columns = (((available + GAP) / (MIN_CARD + GAP)).floor() as usize).max(1);
            let card_width =
                ((available - GAP * (columns - 1) as f32) / columns as f32).max(1.);
            let count = (order.len() + 1).div_ceil(columns);
            virtual_list(cx, count, CARD_HEIGHT + GAP).width(available).height((viewport - 76. - footer).max(150.))
                .rows(
                |row| {
                    order.get(row * columns).map_or(u64::MAX, |&index| u64::from(games[index].id))
                },
                |cx, row_index| {
                    row(cx).width(available).height(CARD_HEIGHT).gap(GAP) + |cx| {
                        let start = row_index * columns;
                        for index in start..(start + columns).min(order.len() + 1) {
                            if let Some(&index) = order.get(index) {
                                let game = &games[index];
                                cx.keyed(u64::from(game.id), |cx| {
                                    if let Some(selected) = game_card(
                                        cx,
                                        game,
                                        chinese,
                                        card_width,
                                        self.backend.as_ref().is_some_and(|b| b.is_running(game.id))
                                            || self.pending_launch.contains(&game.id),
                                    ) {
                                        action = Some(selected);
                                    }
                                });
                            } else if add_card(cx, chinese, card_width) {
                                action = Some(Action::Add);
                            }
                        }
                    };
                },
            );
        };
        if steam {
            self.open_steam();
        }
        match action {
            Some(Action::Edit(id)) => self.open_editor(Some(id)),
            Some(Action::Launch(id)) => {
                if let Some(backend) = &self.backend {
                    self.pending_launch.insert(id);
                    backend.launch(id);
                } else {
                    self.open_editor(Some(id));
                }
            },
            Some(Action::Backup(id)) => {
                self.open_saves(id, SaveAction::Backup);
            },
            Some(Action::Saves(id)) => self.open_saves(id, SaveAction::List),
            Some(Action::Add) => self.open_editor(None),
            None => {},
        }
    }
}

#[component]
#[rustfmt::skip]
pub(super) fn cover(cx: &mut UiContext, game: &Game, width: f32, height: f32) {
    if let Some(asset) = &game.cover {
        net_image(
            cx,
            Some(NetImageSource {
                asset,
                arrived_at: None,
            }),
            NetImageOptions {
                max_side: 512,
                ..Default::default()
            },
        ).size(width, height).aria_label(&game.name);
    } else {
        column(cx).width_percent(100.).height(height).align(Align::Center).justify(Justify::Center)
            .background(Color::Control) + |cx|
        {
            icon(cx, &icons::IMAGE).size(32., 32.).color(Color::Muted);
        };
    }
}

#[component]
#[rustfmt::skip]
fn game_card(
    cx: &mut UiContext,
    game: &Game,
    chinese: bool,
    width: f32,
    running: bool,
) -> Option<Action> {
    let mut action = None;
    column(cx).width(width).height(CARD_HEIGHT).radius(10.).clip(true).background(Color::Panel)
        .border(1., Color::Border) + |cx|
    {
        let clicked = button(cx).aria_label(&game.name).width_percent(100.).height(208.).padding(0.)
            .disabled(running).children(|cx| cover(cx, game, (width - 2.).max(1.), 208.)).response.clicked();
        if clicked {
            action = Some(Action::Launch(game.id));
        }
        column(cx).width_percent(100.).grow(1.).padding_x(12.).padding_y(6.).gap(3.) + |cx| {
            text(cx, &game.name).width_percent(100.).font_size(15).weight(700).ellipsis(true);
            row(cx).width_percent(100.).align(Align::Center).gap(6.) + |cx| {
                let last = if running {
                    tr(chinese, "游玩中", "Playing")
                } else {
                    game.last_played_time.as_deref().and_then(|value| value.get(..10))
                        .unwrap_or(tr(chinese, "未游玩", "Never played"))
                };
                text(cx, last).width(0.).grow(1.).font_size(10).color(Color::Muted).ellipsis(true);
                text(cx, catalog::duration(game.use_time.0)).font_size(10).color(Color::Muted);
            };
            row(cx).width_percent(100.).height(24.).align(Align::Center).gap(6.) + |cx| {
                if icon_button(cx, &icons::PENCIL, tr(chinese, "编辑游戏", "Edit game"), Color::Info) {
                    action = Some(Action::Edit(game.id));
                }
                if icon_button(cx, &icons::CLOUD_UPLOAD, tr(chinese, "备份存档", "Back up saves"),
                    Color::Success) {
                    action = Some(Action::Backup(game.id));
                }
                if icon_button(cx, &icons::REFRESH_CW, tr(chinese, "存档管理", "Manage saves"), Color::Warning) {
                    action = Some(Action::Saves(game.id));
                }
            };
        };
    };
    action
}

#[component]
fn icon_button(cx: &mut UiContext, asset: &SvgAsset, label: &str, color: Color) -> bool {
    button(cx)
        .aria_label(label)
        .width(26.)
        .height(24.)
        .padding(0.)
        .background(Color::Surface)
        .background_alpha(0.)
        .children(|cx| {
            icon(cx, asset).size(14., 14.).color(color);
        })
        .response
        .clicked()
}

#[component]
#[rustfmt::skip]
fn add_card(cx: &mut UiContext, chinese: bool, width: f32) -> bool {
    let label = tr(chinese, "点击添加游戏", "Add a game");
    button(cx).width(width).height(CARD_HEIGHT).radius(10.).border(1., Color::Border).background(Color::Surface)
        .background_alpha(0.).aria_label(label).children(|cx| {
        column(cx).width_percent(100.).height_percent(100.).align(Align::Center).justify(Justify::Center).gap(12.)
        + |cx|
        {
            icon(cx, &icons::CIRCLE_PLUS).size(56., 56.).color(Color::Muted);
            text(cx, label).font_size(14).color(Color::Muted);
        };
    }).response.clicked()
}
