//! 连接二维码：按模块手工绘制，随主题取色。

use std::sync::Arc;

use gpui::prelude::*;
use gpui::{canvas, div, point, px, IntoElement, PathBuilder};

use super::kit::Ui;

pub struct Grid {
    pub side: usize,
    pub cells: Vec<bool>,
}

pub fn make(url: &str) -> Option<Arc<Grid>> {
    let code = qrcode::QrCode::new(url.as_bytes()).ok()?;
    let side = code.width();
    let cells = code
        .to_colors()
        .into_iter()
        .map(|c| c == qrcode::Color::Dark)
        .collect();
    Some(Arc::new(Grid { side, cells }))
}

pub fn qr_view(ui: &Ui, grid: Option<Arc<Grid>>, size: f32) -> impl IntoElement {
    let fg = ui.t.qr_ink;
    div()
        .w(px(size))
        .h(px(size))
        .p(px(12.))
        .rounded(px(10.))
        .bg(ui.t.qr_bg)
        .border_1()
        .border_color(ui.t.line)
        .child(
            div()
                .w_full()
                .h(px(size - 26.))
                .when_some(grid, |d, grid| {
                    d.child(canvas(
                        move |_bounds, _window, _cx| grid.clone(),
                        move |bounds, grid, window, _cx| {
                            let w = f32::from(bounds.size.width);
                            let h = f32::from(bounds.size.height);
                            let side = (grid.side + 8) as f32;
                            let cell = (w.min(h) / side).max(1.);
                            let ox = (w - cell * side) / 2. + cell * 4.;
                            let oy = (h - cell * side) / 2. + cell * 4.;
                            let origin_x = bounds.left();
                            let origin_y = bounds.top();
                            let mut path = PathBuilder::fill();
                            for row in 0..grid.side {
                                for col in 0..grid.side {
                                    if !grid.cells[row * grid.side + col] {
                                        continue;
                                    }
                                    let x = origin_x + px(ox + col as f32 * cell);
                                    let y = origin_y + px(oy + row as f32 * cell);
                                    let x1 = x + px(cell);
                                    let y1 = y + px(cell);
                                    path.move_to(point(x, y));
                                    path.line_to(point(x1, y));
                                    path.line_to(point(x1, y1));
                                    path.line_to(point(x, y1));
                                    path.close();
                                }
                            }
                            if let Ok(path) = path.build() {
                                window.paint_path(path, fg);
                            }
                        },
                    ).size_full())
                }),
        )
}
