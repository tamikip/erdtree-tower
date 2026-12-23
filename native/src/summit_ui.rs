// 登顶选择：打赢第 3 幕 Boss 进入传送门后，在普通结算、隐藏结局（米塔恩 / 黑夜王）和无尽深入之间抉择；
// 打赢第 4 幕隐藏结局 Boss 后，可选择见证结局并结算或携真结局荣光继续深入第 5 幕无尽模式。
use erdtree_tower::{
    ending::{Ending, EndingRelic},
    summit::Pick,
};
use hudhook::imgui::{Condition, ImColor32, Key, Ui, WindowFlags};

const AMBER: [f32; 4] = [0.91, 0.71, 0.29, 1.0];
const CONSORT_GOLD: [f32; 4] = [0.96, 0.88, 0.60, 1.0];
const NIGHT_BLUE: [f32; 4] = [0.49, 0.66, 1.0, 1.0];
const WHITE: [f32; 4] = [0.93, 0.92, 0.88, 1.0];
const MUTED: [f32; 4] = [0.62, 0.60, 0.55, 1.0];
const LOCKED: [f32; 4] = [0.46, 0.44, 0.40, 1.0];
const GUARD: f64 = 0.55;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SummitContext {
    pub relics: Vec<EndingRelic>,
    pub in_finale: Option<Ending>,
    pub dlc_allowed: bool,
    pub party: bool,
}

struct CardSpec {
    pick: Pick,
    label: String,
    lead: String,
    notes: Vec<String>,
    accent: [f32; 4],
    unlocked: bool,
}

fn col(c: [f32; 4], a: f32) -> ImColor32 {
    ImColor32::from_rgba(
        (c[0] * 255.0) as u8,
        (c[1] * 255.0) as u8,
        (c[2] * 255.0) as u8,
        (c[3] * a.clamp(0.0, 1.0) * 255.0) as u8,
    )
}
fn fade(c: [f32; 4], k: f32) -> [f32; 4] {
    [c[0], c[1], c[2], c[3] * k.clamp(0.0, 1.0)]
}
fn ease(elapsed: f64, start: f64, len: f64) -> f32 {
    let t = ((elapsed - start) / len).clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - t).powi(3)
}

fn build_cards(ctx: &SummitContext) -> Vec<CardSpec> {
    if let Some(ending) = ctx.in_finale {
        let rgb = ending.accent_rgb();
        let accent = [
            f32::from(rgb.0) / 255.0,
            f32::from(rgb.1) / 255.0,
            f32::from(rgb.2) / 255.0,
            1.0,
        ];
        return vec![
            CardSpec {
                pick: Pick::Settle,
                label: format!("见证结局 · {}", ending.name()),
                lead: "以真结局结束旅程，返回大赐福".into(),
                notes: vec![
                    ending.epilogue().into(),
                    format!("真结局评分 +{}，永久记录于档案并解锁专属称号", ending.score_bonus()),
                ],
                accent,
                unlocked: true,
            },
            CardSpec {
                pick: Pick::Descend,
                label: "携荣光深入无尽".into(),
                lead: "领取终局 Boss 奖励，进入第 5 幕无尽".into(),
                notes: vec![
                    format!("「{}」真结局与加分已永久锁定，倒下也不会丢失", ending.name()),
                    "每幕缩短为 8 层，继续冲击更高层数与无尽称号".into(),
                ],
                accent: AMBER,
                unlocked: true,
            },
        ];
    }

    let consort_have = Ending::PromisedConsort.unlocked(&ctx.relics);
    let consort_ok = consort_have && ctx.dlc_allowed;
    let consort_notes = if !ctx.dlc_allowed {
        vec![
            "需要安装《黄金树幽影》DLC 方可挑战约定之王拉塔恩".into(),
            "当前客户端未启用 DLC 敌人".into(),
        ]
    } else if consort_have {
        vec![
            "先领第 3 幕奖励，进入终幕小关：篝火 → 商店 → 约定之王拉塔恩".into(),
            "达成真结局评分 +30，解锁称号「约定之王」".into(),
        ]
    } else {
        let missing: Vec<_> = Ending::PromisedConsort
            .missing_relics(&ctx.relics)
            .into_iter()
            .map(|r| format!("缺「{}」（{}）", r.name(), r.source_hint()))
            .collect();
        missing
    };

    let night_ok = Ending::Nightlord.unlocked(&ctx.relics);
    let night_notes = if night_ok {
        vec![
            "先领第 3 幕奖励，进入终幕 4 层：篝火 → 商店 → 先锋夜王 → 黑夜王·赫奥斯托".into(),
            "达成真结局评分 +35，解锁称号「黑夜之王」".into(),
        ]
    } else {
        Ending::Nightlord
            .missing_relics(&ctx.relics)
            .into_iter()
            .map(|r| format!("缺「{}」（{}）", r.name(), r.source_hint()))
            .collect()
    };

    let (ch, ct) = Ending::PromisedConsort.progress(&ctx.relics);
    let (nh, nt) = Ending::Nightlord.progress(&ctx.relics);

    vec![
        CardSpec {
            pick: Pick::Settle,
            label: "黄金律法 · 结算".into(),
            lead: "结束旅程，返回大赐福".into(),
            notes: vec![
                "以普通登顶「黄金律法」结局结算本局".into(),
                "装备与余烬不会带入下一局".into(),
            ],
            accent: AMBER,
            unlocked: true,
        },
        CardSpec {
            pick: Pick::Ending(Ending::PromisedConsort),
            label: if consort_ok {
                "约定之世 · 米塔恩".into()
            } else {
                format!("约定之世 · 未解锁 ({ch}/{ct})")
            },
            lead: if consort_ok {
                "推开神之门，迎战约定之王拉塔恩".into()
            } else {
                "收集米凯拉双信物后解锁隐藏结局".into()
            },
            notes: consort_notes,
            accent: CONSORT_GOLD,
            unlocked: consort_ok,
        },
        CardSpec {
            pick: Pick::Ending(Ending::Nightlord),
            label: if night_ok {
                "永夜降临 · 黑夜王".into()
            } else {
                format!("永夜降临 · 未解锁 ({nh}/{nt})")
            },
            lead: if night_ok {
                "踏入黑夜尽头，迎战黑夜王·赫奥斯托".into()
            } else {
                "收集黑夜双信物后解锁隐藏结局".into()
            },
            notes: night_notes,
            accent: NIGHT_BLUE,
            unlocked: night_ok,
        },
        CardSpec {
            pick: Pick::Descend,
            label: "继续深入 · 无尽".into(),
            lead: "领取 Boss 奖励，直接进入第 4 幕无尽".into(),
            notes: vec![
                "每幕缩短为 8 层，每打通一幕评分 +10".into(),
                "抵达第 5、10、15、20 幕解锁无尽称号".into(),
            ],
            accent: AMBER,
            unlocked: true,
        },
    ]
}

/// 画一帧；选好后返回 `Some(Pick)`。
pub fn draw(ui: &Ui, opened: f64, focus: &mut usize, ctx: &SummitContext) -> Option<Pick> {
    let cards = build_cards(ctx);
    let cols = 2usize;
    let rows = cards.len().div_ceil(cols);
    let size = ui.io().display_size;
    let s = (size[0] / 1600.0).min(size[1] / 900.0);
    let (ox, oy) = ((size[0] - 1600.0 * s) * 0.5, (size[1] - 900.0 * s) * 0.5);
    let p = |x: f32, y: f32| [ox + x * s, oy + y * s];
    let now = ui.time();
    let t = now - opened;
    let ready = t >= GUARD;

    let background = ui.get_background_draw_list();
    crate::oath_art::background(&background, size);
    background
        .add_rect(
            [0.0, 0.0],
            size,
            ImColor32::from_rgba(13, 13, 12, (125.0 + 80.0 * ease(t, 0.0, 0.3)) as u8),
        )
        .filled(true)
        .build();
    drop(background);

    let pressed = |keys: &[Key]| ready && keys.iter().any(|k| ui.is_key_pressed_no_repeat(*k));
    let before = *focus;
    *focus = (*focus).min(cards.len().saturating_sub(1));
    if pressed(&[Key::LeftArrow, Key::GamepadDpadLeft]) && *focus % cols > 0 {
        *focus -= 1;
    }
    if pressed(&[Key::RightArrow, Key::GamepadDpadRight]) && *focus % cols + 1 < cols && *focus + 1 < cards.len() {
        *focus += 1;
    }
    if pressed(&[Key::UpArrow, Key::GamepadDpadUp]) && *focus >= cols {
        *focus -= cols;
    }
    if pressed(&[Key::DownArrow, Key::GamepadDpadDown]) && *focus + cols < cards.len() {
        *focus += cols;
    }
    let mut picked: Option<Pick> = if pressed(&[Key::Enter, Key::KeypadEnter, Key::GamepadFaceDown])
        && cards[*focus].unlocked
    {
        Some(cards[*focus].pick)
    } else {
        None
    };

    let (card_w, card_h, gap_x, gap_y) = if rows == 1 {
        (460.0f32, 286.0f32, 32.0f32, 0.0f32)
    } else {
        (516.0f32, 206.0f32, 26.0f32, 20.0f32)
    };
    let panel_w = if rows == 1 { 1040.0f32 } else { 1140.0f32 };
    let grid_h = rows as f32 * card_h + (rows.saturating_sub(1)) as f32 * gap_y;
    let panel_h = 228.0 + grid_h + if ctx.party { 36.0 } else { 0.0 };

    ui.window("##tower-summit")
        .position([0.0, 0.0], Condition::Always)
        .size(size, Condition::Always)
        .flags(
            WindowFlags::NO_DECORATION
                | WindowFlags::NO_BACKGROUND
                | WindowFlags::NO_MOVE
                | WindowFlags::NO_NAV
                | WindowFlags::NO_SCROLL_WITH_MOUSE,
        )
        .build(|| {
            let font_for = |px: f32| -> (Option<hudhook::imgui::FontStackToken<'_>>, f32) {
                if px >= 22.0 {
                    if let Some(font) = crate::fancy_text::title_font() {
                        return (Some(ui.push_font(font)), 32.0);
                    }
                }
                (None, 20.0)
            };
            let text = |x: f32, y: f32, value: &str, color: [f32; 4], px: f32, align: f32, width: f32| {
                if color[3] <= 0.01 {
                    return;
                }
                let value = crate::i18n::t(value);
                let (_font, base) = font_for(px);
                ui.set_window_font_scale(px / base * s);
                let w = ui.calc_text_size(&value)[0] / s;
                let k = if w > width { (width / w).max(0.60) } else { 1.0 };
                ui.set_window_font_scale(px * k / base * s);
                ui.set_cursor_screen_pos([
                    ox + x * s - ui.calc_text_size(&value)[0] * align,
                    oy + (y + px * (1.0 - k) * 0.5) * s,
                ]);
                ui.text_colored(color, &value);
            };

            let a = ease(t, 0.0, 0.3);
            let rise = (1.0 - ease(t, 0.0, 0.4)) * 18.0;
            let (left, top) = (800.0 - panel_w * 0.5, 450.0 - panel_h * 0.5 + rise);
            let (right, bottom) = (left + panel_w, top + panel_h);
            let header_accent = ctx.in_finale.map_or(AMBER, |e| {
                let (r, g, b) = e.accent_rgb();
                [f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, 1.0]
            });

            {
                let draw = ui.get_window_draw_list();
                draw.add_rect(
                    p(left + 8.0, top + 10.0),
                    p(right + 8.0, bottom + 12.0),
                    ImColor32::from_rgba(0, 0, 0, (125.0 * a) as u8),
                )
                .filled(true)
                .build();
                crate::law_ui::panel(&draw, p(left, top), p(right, bottom), s);
                draw.add_rect_filled_multicolor(
                    p(left, top),
                    p(right, top + 146.0),
                    col(header_accent, 0.20 * a),
                    col(header_accent, 0.20 * a),
                    col(header_accent, 0.0),
                    col(header_accent, 0.0),
                );
                crate::law_ui::ornament(&draw, p(800.0, top + 92.0), 210.0 * s * ease(t, 0.1, 0.4), s);
            }

            let title = ctx
                .in_finale
                .map_or("登顶 · 终局抉择".to_owned(), |e| format!("真结局凯旋 · {}", e.name()));
            let subtitle = ctx.in_finale.map_or(
                "三幕全部打通。你可以直接结算、踏入已解锁的隐藏结局终幕，或继续深入无尽",
                |_| "终局强敌已倒下！本局真结局已永久记录，可立刻见证结局或携荣光深入无尽",
            );
            text(800.0, top + 28.0, &title, fade(header_accent, a), 42.0, 0.5, panel_w - 80.0);
            text(800.0, top + 112.0, subtitle, fade(WHITE, a), 18.0, 0.5, panel_w - 80.0);

            let y0 = top + 156.0;
            let x0 = 800.0 - (card_w * cols as f32 + gap_x * (cols - 1) as f32) * 0.5;
            for (i, card) in cards.iter().enumerate() {
                let col_idx = i % cols;
                let row_idx = i / cols;
                let k = ease(t, 0.12 + i as f64 * 0.07, 0.32);
                let cx = x0 + col_idx as f32 * (card_w + gap_x);
                let cy = y0 + row_idx as f32 * (card_h + gap_y) + (1.0 - k) * 14.0;
                ui.set_cursor_screen_pos(p(cx, cy));
                ui.set_window_font_scale(s);
                if ui.invisible_button(format!("##summit-{i}"), [card_w * s, card_h * s]) && ready {
                    *focus = i;
                    if card.unlocked {
                        picked = Some(card.pick);
                    }
                }
                if ui.is_item_hovered() && ui.io().mouse_delta != [0.0, 0.0] {
                    *focus = i;
                }
                let on = *focus == i;
                let card_accent = if card.unlocked { card.accent } else { LOCKED };
                {
                    let draw = ui.get_window_draw_list();
                    crate::archive_style::card(
                        &draw,
                        p(cx, cy),
                        p(cx + card_w, cy + card_h),
                        on && card.unlocked,
                        ui.is_item_hovered() && card.unlocked,
                        s,
                    );
                    if !card.unlocked {
                        draw.add_rect(
                            p(cx, cy),
                            p(cx + card_w, cy + card_h),
                            ImColor32::from_rgba(8, 8, 8, (115.0 * k) as u8),
                        )
                        .filled(true)
                        .build();
                    }
                    draw.add_rect(
                        p(cx, cy),
                        p(cx + 5.0, cy + card_h),
                        col(card_accent, if on && card.unlocked { 0.95 } else { 0.35 } * k),
                    )
                    .filled(true)
                    .build();
                }

                let inner = card_w - 54.0;
                let title_col = if !card.unlocked {
                    LOCKED
                } else if on {
                    card.accent
                } else {
                    WHITE
                };
                text(cx + 28.0, cy + 20.0, &card.label, fade(title_col, k), 27.0, 0.0, inner);
                text(
                    cx + 28.0,
                    cy + 62.0,
                    &card.lead,
                    fade(if card.unlocked { WHITE } else { MUTED }, k),
                    17.5,
                    0.0,
                    inner,
                );
                {
                    let draw = ui.get_window_draw_list();
                    draw.add_line(
                        p(cx + 28.0, cy + 94.0),
                        p(cx + card_w - 24.0, cy + 94.0),
                        col(WHITE, 0.14 * k),
                    )
                    .thickness(s)
                    .build();
                }
                let row_step = if rows == 1 { 40.0 } else { 36.0 };
                for (r_idx, note) in card.notes.iter().take(3).enumerate() {
                    let ny = cy + 108.0 + r_idx as f32 * row_step;
                    {
                        let draw = ui.get_window_draw_list();
                        let c = p(cx + 33.0, ny + 9.5);
                        let d = 3.8 * s;
                        draw.add_polyline(
                            vec![[c[0], c[1] - d], [c[0] + d, c[1]], [c[0], c[1] + d], [c[0] - d, c[1]]],
                            col(card_accent, if on && card.unlocked { 0.9 } else { 0.45 } * k),
                        )
                        .filled(true)
                        .build();
                    }
                    text(
                        cx + 48.0,
                        ny,
                        note,
                        fade(if on && card.unlocked { WHITE } else { MUTED }, k),
                        16.0,
                        0.0,
                        inner - 20.0,
                    );
                }
            }

            use crate::pad::{self, Tone};
            pad::hints(
                ui,
                p(800.0, bottom - if ctx.party { 68.0 } else { 40.0 }),
                0.5,
                &[(Some(pad::MOVE_X), "选择"), (Some(pad::CONFIRM), "确认")],
                24.0 * s,
                16.0 * s,
                fade(MUTED, a),
                Tone::Light,
            );
            if ctx.party {
                text(
                    800.0,
                    bottom - 34.0,
                    "由房主替全队决定，队友正在等待",
                    fade(MUTED, a),
                    15.5,
                    0.5,
                    panel_w - 80.0,
                );
            }
        });

    if *focus != before {
        crate::sfx::play("hover");
    }
    if picked.is_some() {
        crate::sfx::play("confirm");
    }
    picked
}
