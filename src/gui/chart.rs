//! 吞吐曲线：30 个采样点，阻尼曲线 + 10% 面积填充。

use gpui::prelude::*;
use gpui::{canvas, div, point, px, rgb, Hsla, IntoElement, PathBuilder, Window};

use super::kit::Ui;

struct Prep {
    w: f32,
    h: f32,
    data: Vec<f32>,
}

pub fn line_chart(ui: &Ui, samples: Vec<f32>, height: f32) -> impl IntoElement {
    let accent = ui.t.accent;
    let empty = ui.t.ink3;
    let is_empty = prep_is_empty(&samples);
    div()
        .w_full()
        .h(px(height))
        .relative()
        .child(canvas(
            move |bounds, _window, _cx| {
                let mut data = samples.clone();
                if data.len() < 2 {
                    data = vec![0., 0.];
                }
                Prep {
                    w: f32::from(bounds.size.width),
                    h: f32::from(bounds.size.height),
                    data,
                }
            },
            move |bounds, prep, window, _cx| {
                let idle = prep.data.iter().cloned().fold(0.0f32, f32::max) < 0.01;
                if idle {
                    return;
                }
                let ox = bounds.origin.x;
                let oy = bounds.origin.y;
                let pt = |x: f32, y: f32| point(ox + px(x), oy + px(y));
                let w = prep.w.max(1.);
                let h = prep.h.max(1.);
                let max = prep.data.iter().cloned().fold(0.5f32, f32::max);
                let step = w / (prep.data.len().max(2) - 1) as f32;
                let ys: Vec<f32> = prep
                    .data
                    .iter()
                    .map(|v| h - (v / max) * (h - 18.) - 6.)
                    .collect();

                let mut area = PathBuilder::fill();
                area.move_to(pt(0., h));
                area.line_to(pt(0., ys[0]));
                for i in 1..ys.len() {
                    let x0 = (i - 1) as f32 * step;
                    let x1 = i as f32 * step;
                    let cx = (x0 + x1) / 2.;
                    area.cubic_bezier_to(
                        pt(x1, ys[i]),
                        pt(cx, ys[i - 1]),
                        pt(cx, ys[i]),
                    );
                }
                area.line_to(pt(w, h));
                area.close();
                if let Ok(path) = area.build() {
                    window.paint_path(path, accent.opacity(0.12));
                }

                let mut line = PathBuilder::stroke(px(1.6));
                line.move_to(pt(0., ys[0]));
                for i in 1..ys.len() {
                    let x0 = (i - 1) as f32 * step;
                    let x1 = i as f32 * step;
                    let cx = (x0 + x1) / 2.;
                    line.cubic_bezier_to(
                        pt(x1, ys[i]),
                        pt(cx, ys[i - 1]),
                        pt(cx, ys[i]),
                    );
                }
                if let Ok(path) = line.build() {
                    window.paint_path(path, accent);
                }
            },
        ).size_full())
        .when(is_empty, |d| {
            d.child(
                div()
                    .absolute()
                    .top(px(0.))
                    .left(px(0.))
                    .right(px(0.))
                    .bottom(px(0.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(empty)
                    .child(super::i18n::t(ui.lang, "暂无传输")),
            )
        })
}

fn prep_is_empty(samples: &[f32]) -> bool {
    samples.iter().cloned().fold(0.0f32, f32::max) < 0.01
}

#[allow(dead_code)]
fn unused(_: Hsla, _: Window, _: Hsla) {
    let _ = rgb(0);
}
