//! Draws the PIN keypad over the screen.

use super::*;

pub fn draw(out: &mut Scene, state: &State) {
    let Some(prompt) = &state.pin_prompt else {
        return;
    };
    let language = state.preferences.language;
    let can_recover = matches!(prompt.flow, crate::pin_prompt::Flow::Unlock(_));
    let height = if can_recover { 840. } else { 760. };
    let panel = Rect::new(710., (1080. - height) / 2., 500., height);
    out.modal = Some(panel);
    out.shadow(panel, 28., 100., 24., 0.47);
    out.modal_surface(panel, 28.);
    out.border(panel, 28., 1., c(0xffffff, 0.12));
    out.text(
        language.t(prompt.title_key()),
        Rect::new(panel.x + 36., panel.y + 36., 428., 40.),
        text(26., 700, -0.02),
        WHITE,
        true,
    );
    out.text(
        prompt.error.map_or("", |key| language.t(key)),
        Rect::new(panel.x + 36., panel.y + 84., 428., 30.),
        text(18.4, 500, 0.),
        c(0xff6b61, 1.),
        true,
    );
    for index in 0..crate::pin::PIN_LENGTH {
        let filled = index < prompt.entered.len();
        out.shape(
            Rect::new(panel.x + 160. + index as f32 * 52., panel.y + 140., 24., 24.),
            12.,
            c(0xffffff, if filled { 1. } else { 0.22 }),
        );
    }
    for row in 0..4usize {
        for column in 0..3usize {
            let (target, label) = match (row, column) {
                (3, 0) => (Target::Key(11), language.t("cancel").to_owned()),
                (3, 1) => (Target::Key(0), "0".to_owned()),
                (3, 2) => (Target::Key(10), "<".to_owned()),
                _ => {
                    let digit = row * 3 + column + 1;
                    (Target::Key(digit), digit.to_string())
                }
            };
            let rect = Rect::new(
                panel.x + 42. + column as f32 * 144.,
                panel.y + 200. + row as f32 * 108.,
                128.,
                92.,
            );
            let focused = state.focus == target;
            let style = text(if row == 3 && column == 0 { 20.8 } else { 30. }, 600, -0.02);
            let label_height = style.size * style.line_height;
            out.shape(rect, 16., c(0xffffff, if focused { 0.96 } else { 0.10 }));
            out.text(
                &label,
                Rect::new(
                    rect.x + 8.,
                    rect.y + (rect.h - label_height) / 2.,
                    rect.w - 16.,
                    label_height,
                ),
                style,
                if focused { c(0x242424, 1.) } else { WHITE },
                true,
            );
            out.control(target, rect, false);
        }
    }
    if can_recover {
        let rect = Rect::new(panel.x + 28., panel.y + panel.h - 96., panel.w - 56., 68.);
        let focused = state.focus == Target::Option(0);
        let style = text(20.8, 600, -0.02);
        let label_height = style.size * style.line_height;
        out.shape(rect, 14., c(0xffffff, if focused { 0.96 } else { 0.10 }));
        out.text(
            language.t("pinForgot"),
            Rect::new(
                rect.x + 20.,
                rect.y + (rect.h - label_height) / 2.,
                rect.w - 40.,
                label_height,
            ),
            style,
            if focused { c(0x242424, 1.) } else { WHITE },
            true,
        );
        out.control(Target::Option(0), rect, false);
    }
}
