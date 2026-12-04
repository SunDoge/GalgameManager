use super::*;
use chrono::{DateTime, Utc};
use plico::{Elevation, Position};

const MIN_CARD: f32 = 176.;
const CARD_HEIGHT: f32 = 288.;
const COVER_HEIGHT: f32 = 208.;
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
        let dark = self.dark;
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
        let compact = width < 768.;
        let mut action = None;
        let mut steam = false;
        column(cx).width_percent(100.).height_percent(100.).padding(16.).gap(16.) + |cx| {
            row(cx).min_height(36.).width_percent(100.).align(Align::Center).gap(10.) + |cx| {
                text(cx, title).width(0.).grow(1.).font_size(24).weight(700).ellipsis(true);
                if cfg!(windows) && self.backend.is_some() {
                    steam = icon_text_button(
                        cx,
                        &icons::DOWNLOAD,
                        tr(chinese, "导入 Steam", "Import Steam"),
                        ButtonTone::Default,
                        false,
                    );
                }
                sort_options(cx, &mut self.sort, chinese, dark, compact);
            };
            let columns = (((available + GAP) / (MIN_CARD + GAP)).floor() as usize).max(1);
            let card_width =
                ((available - GAP * (columns - 1) as f32) / columns as f32).max(1.);
            let count = (order.len() + 1).div_ceil(columns);
            virtual_list(cx, count, CARD_HEIGHT + GAP).width(available).height((viewport - 84.).max(150.))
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
                                        dark,
                                        card_width,
                                        self.backend.as_ref().is_some_and(|b| b.is_running(game.id))
                                            || self.pending_launch.contains(&game.id),
                                    ) {
                                        action = Some(selected);
                                    }
                                });
                            } else if add_card(cx, chinese, dark, card_width) {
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
fn sort_options(
    cx: &mut UiContext,
    selected: &mut usize,
    chinese: bool,
    dark: bool,
    compact: bool,
) {
    let options = [
        (&icons::ARROW_UP_0_1, tr(chinese, "默认", "Default")),
        (&icons::ARROW_UP_A_Z, tr(chinese, "名称", "Name")),
        (&icons::CLOCK, tr(chinese, "最近", "Recent")),
        (&icons::HOURGLASS, tr(chinese, "时长", "Time")),
    ];
    icon_segmented(cx, selected, &options, dark, compact);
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
                fit: plico::ImageFit::Cover,
                ..Default::default()
            },
        ).size(width, height).aria_label(&game.name);
    } else {
        column(cx).width(width).height(height).align(Align::Center).justify(Justify::Center)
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
    dark: bool,
    width: f32,
    running: bool,
) -> Option<Action> {
    let mut action = None;
    let card_bg = if dark { Color::Panel } else { Color::Literal(0xffffff) };
    let card_border = subtle_border(dark);
    column(cx)
        .width(width)
        .height(CARD_HEIGHT)
        .radius(12.)
        .clip(true)
        .background(card_bg)
        .border(1., card_border)
        .elevation(Elevation::CONTROL)
        + |cx| {
            // Cover area with hover play overlay or active playing indicator.
            let clicked = button_base(cx, &game.name)
                .width_percent(100.)
                .height(COVER_HEIGHT)
                .disabled(running)
                .children(|cx| {
                    let cover_hovered = cx.hovered();
                    column(cx)
                        .position(Position::Relative)
                        .width_percent(100.)
                        .height(COVER_HEIGHT)
                        .clip(true)
                        + |cx| {
                            let img_scale = if cover_hovered && !running { 1.05 } else { 1. };
                            column(cx)
                                .width_percent(100.)
                                .height(COVER_HEIGHT)
                                .scale(img_scale, img_scale)
                                .transition(360)
                                + |cx| {
                                    cover(cx, game, (width - 2.).max(1.), COVER_HEIGHT);
                                };
                            if running {
                                let reduce = cx.display_preferences().reduce_motion;
                                let (pulse_opacity, ping_scale, ping_opacity) = if reduce {
                                    (1., 1., 0.)
                                } else {
                                    cx.request_animation_frame();
                                    let t = cx.time().now.as_secs_f32();
                                    let pulse = 0.62 + 0.38 * (t * 3.14159).sin().abs();
                                    let ping_phase = (t * 0.85).fract();
                                    (pulse, 1. + ping_phase * 1.4, (1. - ping_phase) * 0.75)
                                };
                                column(cx)
                                    .position(Position::Absolute)
                                    .inset_left(0.)
                                    .inset_right(0.)
                                    .inset_top(0.)
                                    .inset_bottom(0.)
                                    .background(Color::Literal(0x000000))
                                    .background_alpha(0.6)
                                    .backdrop_blur(2.)
                                    .border_bottom(4., Color::Literal(0x10b981))
                                    .align(Align::Center)
                                    .justify(Justify::Center)
                                    .gap(8.)
                                    + |cx| {
                                        column(cx).opacity(pulse_opacity) + |cx| {
                                            icon(cx, &icons::GAMEPAD_2)
                                                .size(44., 44.)
                                                .color(Color::Literal(0x34d399));
                                        };
                                        text(cx, tr(chinese, "游玩中", "PLAYING"))
                                            .font_size(11)
                                            .weight(700)
                                            .color(Color::Literal(0xd1fae5));
                                        // Top-right animated ping dot
                                        column(cx)
                                            .position(Position::Absolute)
                                            .inset_top(12.)
                                            .inset_right(12.)
                                            .square(10.)
                                            .radius(999.)
                                            .background(Color::Literal(0x34d399))
                                            .scale(ping_scale, ping_scale)
                                            .opacity(ping_opacity)
                                            .end();
                                        column(cx)
                                            .position(Position::Absolute)
                                            .inset_top(12.)
                                            .inset_right(12.)
                                            .square(10.)
                                            .radius(999.)
                                            .background(Color::Literal(0x10b981))
                                            .end();
                                    };
                            } else {
                                let play_scale = if cover_hovered { 1. } else { 0.86 };
                                column(cx)
                                    .position(Position::Absolute)
                                    .inset_left(0.)
                                    .inset_right(0.)
                                    .inset_top(0.)
                                    .inset_bottom(0.)
                                    .background(Color::Literal(0x000000))
                                    .background_alpha(if dark { 0.48 } else { 0.32 })
                                    .backdrop_blur(if cover_hovered { 2. } else { 0. })
                                    .opacity(if cover_hovered { 1. } else { 0. })
                                    .align(Align::Center)
                                    .justify(Justify::Center)
                                    .transition(220)
                                    + |cx| {
                                        column(cx)
                                            .scale(play_scale, play_scale)
                                            .transition(220)
                                            + |cx| {
                                                icon(cx, &icons::CIRCLE_PLAY)
                                                    .size(52., 52.)
                                                    .color(Color::Literal(0xffffff));
                                            };
                                    };
                            }
                        };
                })
                .response
                .clicked();
            if clicked {
                action = Some(Action::Launch(game.id));
            }

            // Info & hover-reveal action toolbar area.
            column(cx)
                .position(Position::Relative)
                .width_percent(100.)
                .grow(1.)
                .padding_x(14.)
                .padding_y(10.)
                .justify(Justify::Center)
                .gap(6.)
                .clip(true)
                + |cx| {
                    let info_hovered = cx.hovered();
                    let title_size = if game.name.chars().count() > 12 { 14 } else { 15 };
                    let info_opacity = if info_hovered { 0.35 } else { 1. };

                    column(cx)
                        .width_percent(100.)
                        .gap(6.)
                        .opacity(info_opacity)
                        .transition(180)
                        + |cx| {
                            text(cx, &game.name)
                                .width_percent(100.)
                                .font_size(title_size)
                                .weight(700)
                                .ellipsis(true);
                            row(cx).width_percent(100.).align(Align::Center).gap(6.) + |cx| {
                                let last = if running {
                                    tr(chinese, "游玩中", "Playing").to_owned()
                                } else {
                                    format_relative_time(
                                        game.last_played_time.as_deref(),
                                        chinese,
                                    )
                                };
                                text(cx, last)
                                    .width(0.)
                                    .grow(1.)
                                    .font_size(11)
                                    .color(Color::Muted)
                                    .ellipsis(true);
                                text(cx, catalog::duration(game.use_time.0))
                                    .font_size(11)
                                    .weight(550)
                                    .color(Color::Muted)
                                    .tabular_nums(true)
                                    .no_wrap();
                            };
                        };

                    let bar_bg = Color::Literal(if dark { 0x1e293b } else { 0xffffff });
                    let bar_border = Color::Literal(if dark { 0x475569 } else { 0xf1f5f9 });
                    row(cx)
                        .position(Position::Absolute)
                        .inset_left(0.)
                        .inset_right(0.)
                        .inset_top(0.)
                        .inset_bottom(0.)
                        .padding_x(8.)
                        .align(Align::Center)
                        .justify(Justify::SpaceAround)
                        .background(bar_bg)
                        .background_alpha(0.9)
                        .backdrop_blur(6.)
                        .border_top(1., bar_border)
                        .translate(0., if info_hovered { 0. } else { 80. })
                        .opacity(if info_hovered { 1. } else { 0. })
                        .disabled(!info_hovered)
                        .transition(240)
                        + |cx| {
                            if card_action_button(
                                cx,
                                &icons::PENCIL,
                                tr(chinese, "编辑游戏", "Edit game"),
                                Color::Info,
                                dark,
                            ) {
                                action = Some(Action::Edit(game.id));
                            }
                            if card_action_button(
                                cx,
                                &icons::CLOUD_UPLOAD,
                                tr(chinese, "备份存档", "Back up saves"),
                                Color::Success,
                                dark,
                            ) {
                                action = Some(Action::Backup(game.id));
                            }
                            if card_action_button(
                                cx,
                                &icons::REFRESH_CW,
                                tr(chinese, "存档管理", "Manage saves"),
                                Color::Warning,
                                dark,
                            ) {
                                action = Some(Action::Saves(game.id));
                            }
                        };
                };
        };
    action
}

#[component]
fn card_action_button(
    cx: &mut UiContext,
    asset: &SvgAsset,
    label: &str,
    color: Color,
    dark: bool,
) -> bool {
    tooltip(cx, label)
        .children(|cx| {
            button_base(cx, label)
                .width(38.)
                .height(38.)
                .radius(8.)
                .children(|cx| {
                    let hovered = cx.hovered();
                    let hover_bg = Color::Literal(if dark { 0x334155 } else { 0xf1f5f9 });
                    let icon_scale = if hovered { 1.12 } else { 1. };
                    row(cx)
                        .width_percent(100.)
                        .height_percent(100.)
                        .radius(8.)
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .background(hover_bg)
                        .background_alpha(if hovered { 1. } else { 0. })
                        .scale(icon_scale, icon_scale)
                        .transition(150)
                        + |cx| {
                            icon(cx, asset).size(20., 20.).color(color);
                        };
                })
                .response
                .clicked()
        })
        .inner
}

#[component]
#[rustfmt::skip]
fn add_card(cx: &mut UiContext, chinese: bool, dark: bool, width: f32) -> bool {
    let label = tr(chinese, "点击添加游戏", "Add a game");
    button_base(cx, label)
        .width(width)
        .height(CARD_HEIGHT)
        .radius(12.)
        .children(|cx| {
            let hovered = cx.hovered();
            let bg = Color::Literal(if dark { 0x1e293b } else { 0xf8fafc });
            let border_color = if hovered {
                Color::Accent
            } else {
                Color::Literal(if dark { 0x475569 } else { 0xd1d5db })
            };
            column(cx)
                .width_percent(100.)
                .height_percent(100.)
                .radius(12.)
                .border(2., border_color)
                .background(bg)
                .background_alpha(if hovered { 0.7 } else { 0. })
                .align(Align::Center)
                .justify(Justify::Center)
                .gap(12.)
                .transition(180)
                + |cx| {
                    let plus_scale = if hovered { 1.08 } else { 1. };
                    column(cx).scale(plus_scale, plus_scale).transition(200) + |cx| {
                        icon(cx, &icons::CIRCLE_PLUS)
                            .size(56., 56.)
                            .color(if hovered { Color::Accent } else { Color::Muted });
                    };
                    text(cx, label)
                        .font_size(14)
                        .color(if hovered { Color::Foreground } else { Color::Muted });
                };
        })
        .response
        .clicked()
}

fn format_relative_time(iso: Option<&str>, chinese: bool) -> String {
    let Some(raw) = iso else {
        return tr(chinese, "未游玩", "Never played").to_owned();
    };
    let Ok(parsed) = DateTime::parse_from_rfc3339(raw) else {
        return raw.get(..10).unwrap_or(raw).to_owned();
    };
    let elapsed = Utc::now().signed_duration_since(parsed.with_timezone(&Utc));
    let secs = elapsed.num_seconds();
    if secs < 0 {
        return raw.get(..10).unwrap_or(raw).to_owned();
    }
    if secs < 60 {
        return tr(chinese, "刚刚", "Just now").to_owned();
    }
    let mins = secs / 60;
    if mins < 60 {
        return if chinese { format!("{mins} 分钟前") } else { format!("{mins}m ago") };
    }
    let hours = mins / 60;
    if hours < 24 {
        return if chinese { format!("{hours} 小时前") } else { format!("{hours}h ago") };
    }
    let days = hours / 24;
    if days < 30 {
        return if chinese { format!("{days} 天前") } else { format!("{days}d ago") };
    }
    let months = days / 30;
    if months < 12 {
        return if chinese { format!("{months} 个月前") } else { format!("{months}mo ago") };
    }
    let years = days / 365;
    if chinese { format!("{years} 年前") } else { format!("{years}y ago") }
}
