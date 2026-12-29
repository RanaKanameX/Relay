//! 六个视图与窗口外壳（自绘 40px 顶栏 + 226px 侧栏）。

use gpui::prelude::*;
use gpui::{
    div, px, App, ClickEvent, Context, Div, FontWeight, IntoElement, SharedString, Window,
    WindowControlArea,
};

use super::app::{
    ago, clock, fmt_bytes, fmt_ms, span, Filter, RelayApp, SendTask, View,
};
use super::chart::line_chart;
use super::icons::{brand, filled_pause, icon, I};
use super::kit::{
    btn, btn_base, btn_icon, btn_rich, card, card_head, chip, field, input_style, meta, mono,
    page_head, segment, select_box, serif, switch, tag, text, text_w, toast, Ui, BtnKind,
};
use super::qr;
use super::text_input::TextInput;
use super::theme::{self, ThemeMode};

impl RelayApp {
    // ---------------- 外壳 ----------------

    fn titlebar(&mut self, ui: &Ui, cx: &mut Context<Self>) -> Div {
        let mode = self.mode;
        let theme_icon = match mode {
            ThemeMode::System => I::Monitor,
            ThemeMode::Light => I::Sun,
            ThemeMode::Dark => I::Moon,
        };
        let theme_btn = div()
            .id("themeBtn")
            .w(px(34.))
            .h(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .cursor_pointer()
            .hover(|s| s.bg(ui.t.raised))
            .child(icon(theme_icon, 17.0, ui.t.ink3))
            .on_click(cx.listener(move |this, _, _window, cx| {
                this.apply_theme(mode.next(), cx);
            }));

        let controls = div()
            .flex()
            .items_center()
            .child(wc(ui, WindowControlArea::Min, "wc-min", wc_min(ui)))
            .child(wc(ui, WindowControlArea::Max, "wc-max", wc_max(ui)))
            .child(wc(ui, WindowControlArea::Close, "wc-close", wc_close(ui)));

        div()
            .h(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(14.))
            .bg(ui.t.paper)
            .border_b(px(1.))
            .border_color(ui.t.line_soft)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(brand(18.0, ui.t.accent))
                    .child(text_w(
                        ui,
                        "Relay",
                        13.5,
                        ui.t.ink,
                        FontWeight::SEMIBOLD,
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(theme_btn)
            .child(controls)
    }

    fn side(&mut self, ui: &Ui, collapsed: bool, cx: &mut Context<Self>) -> Div {
        let width = if collapsed { 68. } else { 226. };
        let mut body = div()
            .flex()
            .flex_col()
            .w(px(width))
            .flex_none()
            .h_full()
            .bg(ui.t.side)
            .border_r(px(1.))
            .border_color(ui.t.line)
            .pt(px(14.))
            .px(px(12.))
            .pb(px(12.));

        let host = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(8.))
            .pt(px(8.))
            .pb(px(12.))
            .mb(px(14.))
            .border_b(px(1.))
            .border_color(ui.t.line_soft)
            .when(collapsed, |d| d.justify_center().px(px(0.)))
            .child(
                div()
                    .w(px(30.))
                    .h(px(30.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .bg(ui.t.card)
                    .border_1()
                    .border_color(ui.t.line)
                    .child(icon(I::Monitor, 16.0, ui.t.ink2)),
            )
            .when(!collapsed, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .child(text_w(
                            ui,
                            if self.cfg.device_name.is_empty() {
                                "RELAY".to_string()
                            } else {
                                self.cfg.device_name.clone()
                            },
                            12.5,
                            ui.t.ink,
                            FontWeight::SEMIBOLD,
                        ))
                        .child(mono(
                            ui,
                            if self.accent_url().is_empty() {
                                self.ui_str("未连接网络")
                            } else {
                                format!("{}:{}", self.cfg.lan_ip, self.cfg.port)
                            },
                            10.5,
                            ui.t.ink3,
                        )),
                )
            });
        body = body.child(host);

        let mut nav = div().flex().flex_col().gap(px(2.));
        for (view, ic, label) in [
            (View::Connect, I::Link, "连接"),
            (View::Transfers, I::Swap, "传输"),
            (View::Text, I::Type, "文字"),
            (View::Shared, I::Folder, "共享"),
        ] {
            nav = nav.child(self.nav_item(ui, collapsed, view, ic, label, cx));
        }
        body = body.child(nav);

        let mut foot = div()
            .mt_auto()
            .pt(px(12.))
            .flex()
            .flex_col()
            .child(self.nav_item(ui, collapsed, View::Settings, I::Gear, "设置", cx))
            .child(
                div()
                    .mt(px(10.))
                    .pt(px(12.))
                    .border_t(px(1.))
                    .border_color(ui.t.line_soft)
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .when(collapsed, |d| d.items_center())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .child(
                                div()
                                    .w(px(6.))
                                    .h(px(6.))
                                    .rounded(px(3.))
                                    .bg(if self.cfg.online {
                                        ui.t.good
                                    } else {
                                        ui.t.ink3
                                    }),
                            )
                            .when(!collapsed, |d| {
                                d.child(text(
                                    ui,
                                    if self.cfg.online {
                                        self.ui_str("局域网运行中")
                                    } else {
                                        self.ui_str("服务已停止")
                                    },
                                    12.0,
                                    ui.t.ink2,
                                ))
                            }),
                    )
                    .when(!collapsed, |d| {
                        let mut sig = div().flex().items_center().gap(px(1.5));
                        sig = sig.child(
                            div()
                                .w(px(5.2))
                                .h(px(5.2))
                                .flex_none()
                                .rounded(px(2.6))
                                .bg(ui.t.ink3),
                        );
                        for _ in 0..4 {
                            sig = sig.child(
                                div().w(px(3.)).h(px(1.)).flex_none().bg(ui.t.ink3),
                            );
                        }
                        sig = sig.child(
                            div()
                                .w(px(4.8))
                                .h(px(4.8))
                                .flex_none()
                                .rounded(px(2.4))
                                .border_1()
                                .border_color(ui.t.ink3),
                        );
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(sig)
                                .child(text(
                                    ui,
                                    super::i18n::devices(self.lang, self.devices.len()),
                                    11.0,
                                    ui.t.ink3,
                                )),
                        )
                    }),
            );
        foot = foot;
        body = body.child(foot);
        body
    }

    fn nav_item(
        &mut self,
        ui: &Ui,
        collapsed: bool,
        view: View,
        ic: I,
        label: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let on = self.view == view;
        div()
            .id(SharedString::from(format!("nav-{label}")))
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(34.))
            .px(px(if collapsed { 0. } else { 10. }))
            .w(px(if collapsed { 36. } else { 0. }))
            .when(!collapsed, |d| d.w_full())
            .when(collapsed, |d| d.justify_center().mx_auto())
            .rounded(px(8.))
            .cursor_pointer()
            .border_1()
            .border_color(if on { ui.t.line } else { ui.t.side })
            .bg(if on { ui.t.card } else { ui.t.side })
            .hover(|s| s.bg(if on { ui.t.card } else { ui.t.nav_hover }))
            .child(icon(
                ic,
                18.0,
                if on { ui.t.accent } else { ui.t.ink3 },
            ))
            .when(!collapsed, |d| {
                d.child(text_w(
                    ui,
                    self.ui_str(label),
                    13.0,
                    if on { ui.t.ink } else { ui.t.ink2 },
                    FontWeight::MEDIUM,
                ))
            })
            .on_click(cx.listener(move |this, _, _window, cx| {
                this.set_view(view, cx);
            }))
    }

    fn main(&mut self, ui: &Ui, width: f32, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let body = match self.view {
            View::Connect => self.view_connect(ui, width, cx),
            View::Transfers => self.view_transfers(ui, cx),
            View::Text => self.view_text(ui, cx),
            View::Shared => self.view_shared(ui, cx),
            View::Settings => self.view_settings(ui, cx),
            View::About => self.view_about(ui, cx),
        };
        div()
            .id("viewBody")
            .track_scroll(&self.scroll_handle)
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .overflow_y_scroll()
            .bg(ui.t.paper)
            .px(px(if width < 1000. { 22. } else { 26. }))
            .pt(px(20.))
            .pb(px(26.))
            .child(body)
    }

    // ---------------- 连接 ----------------

    fn view_connect(&mut self, ui: &Ui, width: f32, cx: &mut Context<Self>) -> Div {
        let online = self.cfg.online;
        let svc_label = if online {
            self.ui_str("停止服务")
        } else {
            self.ui_str("开启服务")
        };
        let svc = btn(
            ui,
            "svcHead",
            svc_label,
            if online { BtnKind::Normal } else { BtnKind::Primary },
            cx.listener(move |this, _, _, cx| this.toggle_service(!online, cx)),
        );
        let head = page_head(
            ui,
            "连接",
            Some(self.ui_str("同一 Wi-Fi、局域网或手机热点下的设备均可访问")),
            svc,
        );

        if !online {
            let start = btn(
                ui,
                "svcStart",
                self.ui_str("开启服务"),
                BtnKind::Primary,
                cx.listener(|this, _, _, cx| this.toggle_service(true, cx)),
            );
            return div().flex().flex_col().child(head).child(
                card(ui)
                    .p(px(0.))
                    .child(
                        div()
                            .min_h(px(340.))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(8.))
                            .py(px(40.))
                            .px(px(24.))
                            .child(
                                div()
                                    .w(px(44.))
                                    .h(px(44.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(12.))
                                    .bg(ui.t.raised)
                                    .mb(px(4.))
                                    .child(filled_pause(22.0, ui.t.ink3)),
                            )
                            .child(text_w(
                                ui,
                                self.ui_str("服务已停止"),
                                15.0,
                                ui.t.ink,
                                FontWeight::SEMIBOLD,
                            ))
                            .child(
                                text(
                                    ui,
                                    self.ui_str("其他设备暂时无法连接这台电脑。开启后二维码与配对码会重新生成。"),
                                    12.5,
                                    ui.t.ink3,
                                )
                                .max_w(px(300.))
                                .mb(px(8.)),
                            )
                            .child(start),
                    ),
            );
        }

        let left_w = if width < 1040. {
            290.
        } else if width < 1180. {
            310.
        } else {
            356.
        };
        let qr_side = if width < 1040. { 200. } else { 216. };
        let qr_card = card(ui)
            .flex_none()
            .w(px(left_w))
            .pt(px(14.))
            .pb(px(8.))
            .px(px(16.))
            .flex()
            .flex_col()
            .child(card_head(
                ui,
                "扫码连接",
                link_btn(ui, "qrRefresh", I::Refresh, &self.ui_str("刷新二维码"), cx.listener(
                    |this, _, _, cx| this.rotate_key(cx),
                )),
            ))
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(if let Some(grid) = self.grid.clone() {
                        qr::qr_view(ui, Some(grid), qr_side + 32.).into_any_element()
                    } else {
                        div()
                            .w(px(qr_side + 32.))
                            .h(px(qr_side + 32.))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(5.))
                            .rounded(px(8.))
                            .bg(ui.t.raised)
                            .border_1()
                            .border_color(ui.t.line_soft)
                            .child(text(
                                ui,
                                self.ui_str("未检测到局域网地址"),
                                12.5,
                                ui.t.ink3,
                            ))
                            .child(text(
                                ui,
                                self.ui_str("连上 Wi-Fi 或网线后再刷新"),
                                11.5,
                                ui.t.ink3,
                            ))
                            .into_any_element()
                    }),
            )
            .child(
                div()
                    .text_center()
                    .mt(px(8.))
                    .child(text(
                        ui,
                        if self.grid.is_some() {
                            self.ui_str("扫描后自动验证")
                        } else {
                            self.ui_str("连上局域网后自动生成")
                        },
                        11.5,
                        ui.t.ink3,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .gap(px(12.))
                    .px(px(2.))
                    .pt(px(10.))
                    .pb(px(8.))
                    .mt(px(8.))
                    .border_t(px(1.))
                    .border_color(ui.t.line_soft)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .mb(px(2.))
                                    .child(
                                        div()
                                            .w(px(6.))
                                            .h(px(6.))
                                            .rounded(px(3.))
                                            .bg(ui.t.accent),
                                    )
                                    .child(text(ui, self.ui_str("配对码"), 11.5, ui.t.ink3)),
                            )
                            .child(
                                div()
                                    .font(theme::sans(FontWeight::MEDIUM))
                                    .text_size(px(25.))
                                    .line_height(px(29.))
                                    .text_color(ui.t.ink)
                                    .child(if self.pair.code.is_empty() {
                                        "— — —".to_string()
                                    } else {
                                        self.pair.code.clone()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .pb(px(4.))
                            .child(mono(
                                ui,
                                format!(
                                    "{:02}:{:02}",
                                    self.pair.left / 60,
                                    self.pair.left % 60
                                ),
                                12.0,
                                ui.t.ink2,
                            ))
                            .child(btn_icon(
                                ui,
                                "pairRefresh",
                                I::Refresh,
                                16.0,
                                cx.listener(|this, _, _, cx| this.rotate_pair(cx)),
                            )),
                    ),
            );

        let url = self.accent_url();
        let addr_card = card(ui)
            .flex()
            .flex_col()
            .child(card_head(
                ui,
                "访问地址",
                link_btn(ui, "addrRefresh", I::Refresh, &self.ui_str("刷新"), cx.listener(
                    |this, _, _, cx| this.refresh_addr(cx),
                )),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .h(px(36.))
                            .flex()
                            .items_center()
                            .px(px(12.))
                            .rounded(px(8.))
                            .bg(ui.t.raised)
                            .border_1()
                            .border_color(ui.t.line_soft)
                            .child(
                                mono(
                                    ui,
                                    if url.is_empty() {
                                        self.ui_str("未获取到局域网地址")
                                    } else {
                                        url.clone()
                                    },
                                    13.5,
                                    if url.is_empty() { ui.t.ink3 } else { ui.t.ink },
                                )
                                .truncate(),
                            ),
                    )
                    .child(btn(
                        ui,
                        "copyAddr",
                        self.ui_str("复制"),
                        BtnKind::Normal,
                        cx.listener(|this, _, _, cx| this.copy_addr(cx)),
                    ).h(px(36.))),
            )
            .when(url.is_empty(), |d| {
                d.child(
                    div()
                        .mt(px(9.))
                        .child(text(
                            ui,
                            self.ui_str("未检测到局域网地址。请确认已连接 Wi-Fi 或网线后刷新。"),
                            11.5,
                            ui.t.bad,
                        )),
                )
            });

        let mut dev_list = div().flex().flex_col().flex_1();
        if self.devices.is_empty() {
            dev_list = dev_list.child(
                div()
                    .min_h(px(140.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(text(ui, self.ui_str("还没有设备连接"), 12.5, ui.t.ink3)),
            );
        } else {
            for (ix, d) in self.devices.clone().into_iter().enumerate() {
                let mobile = {
                    let n = d.name.to_lowercase();
                    n.contains("iphone") || n.contains("android") || n.contains("ipad") || n.contains("pixel")
                };
                let created = d.created;
                let _ = created;
                let id = d.id.clone();
                let row = div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .py(px(10.))
                    .min_h(px(52.))
                    .when(ix > 0, |x| {
                        x.border_t(px(1.)).border_color(ui.t.line_soft)
                    })
                    .child(
                        div()
                            .w(px(28.))
                            .h(px(28.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(7.))
                            .bg(ui.t.raised)
                            .child(icon(
                                if mobile { I::Phone } else { I::Monitor },
                                15.0,
                                ui.t.ink2,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .child(text(ui, d.name.clone(), 13.0, ui.t.ink).truncate())
                            .child(mono(
                                ui,
                                format!(
                                    "{} · {}",
                                    d.ip,
                                    if d.method == "key" {
                                        self.ui_str("扫码直连")
                                    } else {
                                        self.ui_str("配对码")
                                    }
                                ),
                                11.5,
                                ui.t.ink3,
                            ).truncate()),
                    )
                    .child(mono(
                        ui,
                        ago(
                            self.lang,
                            crate::state::now().saturating_sub(d.last_seen),
                        ),
                        11.5,
                        ui.t.ink3,
                    ))
                    .child(btn(
                        ui,
                        SharedString::from(format!("kick-{ix}")),
                        self.ui_str("断开"),
                        BtnKind::SmallGhost,
                        cx.listener(move |this, _, _, cx| this.kick(id.clone(), cx)),
                    ));
                dev_list = dev_list.child(row);
            }
        }
        let dev_card = card(ui)
            .flex()
            .flex_col()
            .flex_1()
            .child(card_head(
                ui,
                "已连接",
                text(
                    ui,
                    super::i18n::devices(self.lang, self.devices.len()),
                    11.5,
                    ui.t.ink3,
                ),
            ))
            .child(dev_list);

        let mut running = self.sends.iter().filter(|t| !t.done).collect::<Vec<_>>();
        running.sort_by_key(|t| t.id);
        let running_rows: Vec<SendTask> = running.into_iter().cloned().collect();
        let mut tx_list = div().flex().flex_col();
        if running_rows.is_empty() {
            tx_list = tx_list.child(
                div()
                    .py(px(18.))
                    .child(text(ui, self.ui_str("没有正在进行的传输"), 12.5, ui.t.ink3)),
            );
        } else {
            for t in running_rows {
                tx_list = tx_list.child(send_row_running(ui, &t, cx, true));
            }
        }
        let running_card = card(ui)
            .mt(px(16.))
            .child(card_head(
                ui,
                "进行中",
                link_btn(ui, "allTx", I::ChevR, &self.ui_str("全部记录"), cx.listener(
                    |this, _, _, cx| this.set_view(View::Transfers, cx),
                )),
            ))
            .child(tx_list);

        div()
            .flex()
            .flex_col()
            .child(head)
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .items_start()
                    .child(qr_card)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(16.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(addr_card)
                            .child(dev_card),
                    ),
            )
            .child(running_card)
    }

    // ---------------- 传输 ----------------

    fn view_transfers(&mut self, ui: &Ui, cx: &mut Context<Self>) -> Div {
        let send = btn_rich(
            ui,
            "sendFiles",
            BtnKind::Primary,
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(icon(I::Send, 15.0, ui.t.paper))
                .child(self.ui_str("发送文件")),
            cx.listener(|this, _, _, cx| this.pick_files(cx)),
        );
        let head = page_head(
            ui,
            "传输",
            Some(format!(
                "{} · {}",
                self.ui_str("本次会话"),
                span(self.lang, self.stats.uptime)
            )),
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(btn(
                    ui,
                    "clearHist",
                    self.ui_str("清除已完成"),
                    BtnKind::Ghost,
                    cx.listener(|this, _, _, cx| this.clear_history(cx)),
                ))
                .child(send),
        );

        let legend = div()
            .flex()
            .gap(px(16.))
            .pt(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .w(px(14.))
                            .h(px(2.))
                            .rounded(px(2.))
                            .mr(px(6.))
                            .bg(ui.t.accent),
                    )
                    .child(text(ui, self.ui_str("已发送"), 11.5, ui.t.ink3))
                    .child(
                        mono(ui, fmt_bytes(self.stats.sent), 12.0, ui.t.ink)
                            .ml(px(5.)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .w(px(14.))
                            .h(px(2.))
                            .rounded(px(2.))
                            .mr(px(6.))
                            .bg(ui.t.ink3.opacity(0.55)),
                    )
                    .child(text(ui, self.ui_str("已接收"), 11.5, ui.t.ink3))
                    .child(
                        mono(ui, fmt_bytes(self.stats.recv), 12.0, ui.t.ink)
                            .ml(px(5.)),
                    ),
            );

        let chart_card = card(ui)
            .pt(px(16.))
            .pb(px(10.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(20.))
                    .mb(px(6.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(text_w(
                                ui,
                                self.ui_str("吞吐"),
                                13.0,
                                ui.t.ink,
                                FontWeight::SEMIBOLD,
                            ))
                            .child(
                                mono(
                                    ui,
                                    self.ui_str("最近 60 秒 · MB/s"),
                                    11.0,
                                    ui.t.ink3,
                                )
                                .mt(px(3.)),
                            ),
                    )
                    .child(legend),
            )
            .child(line_chart(ui, self.samples.clone(), 196.));

        let mut done = self
            .sends
            .iter()
            .filter(|t| t.done)
            .cloned()
            .collect::<Vec<_>>();
        done.sort_by_key(|t| t.id);
        let mut done_list = div().flex().flex_col();
        for t in done.iter() {
            done_list = done_list.child(send_row_done(ui, t, self.cfg.keep_days, self.lang));
        }
        let send_card = card(ui).mt(px(16.)).child(card_head(
            ui,
            "发送",
            text(
                ui,
                super::i18n::tf(self.lang, "{n} 项", &[("n", &done.len().to_string())]),
                11.0,
                ui.t.ink3,
            ),
        ));
        let send_card = if done.is_empty() {
            None
        } else {
            Some(send_card.child(done_list))
        };

        let filter = self.filter;
        let filters = div()
            .flex()
            .gap(px(4.))
            .child(chip(
                ui,
                "fAll",
                &self.ui_str("全部"),
                filter == Filter::All,
                cx.listener(|this, _, _, cx| {
                    this.filter = Filter::All;
                    cx.notify();
                }),
            ))
            .child(chip(
                ui,
                "fRun",
                &self.ui_str("进行中"),
                filter == Filter::Run,
                cx.listener(|this, _, _, cx| {
                    this.filter = Filter::Run;
                    cx.notify();
                }),
            ))
            .child(chip(
                ui,
                "fOk",
                &self.ui_str("已完成"),
                filter == Filter::Ok,
                cx.listener(|this, _, _, cx| {
                    this.filter = Filter::Ok;
                    cx.notify();
                }),
            ))
            .child(chip(
                ui,
                "fFail",
                &self.ui_str("失败"),
                filter == Filter::Fail,
                cx.listener(|this, _, _, cx| {
                    this.filter = Filter::Fail;
                    cx.notify();
                }),
            ));

        let rows: Vec<_> = self
            .hist
            .iter()
            .filter(|h| match filter {
                Filter::Run => false,
                Filter::Ok => h.ok,
                Filter::Fail => !h.ok,
                Filter::All => true,
            })
            .take(60)
            .cloned()
            .collect();

        let mut body = div().flex().flex_col();
        if rows.is_empty() {
            body = body.child(
                div()
                    .py(px(20.))
                    .w_full()
                    .text_center()
                    .child(text(ui, self.ui_str("暂无记录"), 12.5, ui.t.ink3)),
            );
        } else {
            for (ix, h) in rows.into_iter().enumerate() {
                let dir_icon = if h.dir == "up" { I::Down } else { I::Up };
                let path = h.path.clone();
                let name = h.name.clone();
                let dir = h.dir.clone();
                let device = if h.device.is_empty() {
                    "—".to_string()
                } else {
                    super::i18n::tm(self.lang, &h.device)
                };
                let reveal = move |this: &mut RelayApp, cx: &mut Context<RelayApp>| {
                    let p = if !path.is_empty() {
                        path.clone()
                    } else if dir == "up" {
                        if this.cfg.recv_dir.is_empty() {
                            String::new()
                        } else {
                            format!(
                                "{}\\{}",
                                this.cfg.recv_dir.trim_end_matches(['\\', '/']),
                                name
                            )
                        }
                    } else {
                        String::new()
                    };
                    if p.is_empty() {
                        this.show_toast(
                            super::i18n::t(this.lang, "这条记录没有对应的本机文件"),
                            cx,
                        );
                    } else {
                        this.reveal(p, cx);
                    }
                };
                let row = div()
                    .flex()
                    .items_center()
                    .h(px(44.))
                    .border_b(px(1.))
                    .border_color(ui.t.line_soft)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(icon(dir_icon, 15.0, ui.t.ink3))
                            .child(text(ui, h.name.clone(), 13.0, ui.t.ink).truncate()),
                    )
                    .child(
                        div()
                            .w(px(110.))
                            .flex_none()
                            .child(text(ui, device, 12.5, ui.t.ink2).truncate()),
                    )
                    .child(
                        div()
                            .w(px(78.))
                            .flex_none()
                            .flex()
                            .justify_end()
                            .child(mono(ui, fmt_bytes(h.size), 11.5, ui.t.ink2)),
                    )
                    .child(
                        div()
                            .w(px(78.))
                            .flex_none()
                            .flex()
                            .justify_end()
                            .child(mono(
                                ui,
                                fmt_ms(self.lang, h.ms),
                                11.5,
                                ui.t.ink2,
                            )),
                    )
                    .child(
                        div()
                            .w(px(86.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .w(px(5.))
                                    .h(px(5.))
                                    .rounded(px(3.))
                                    .bg(if h.ok { ui.t.good } else { ui.t.bad }),
                            )
                            .child(text(
                                ui,
                                if h.ok {
                                    self.ui_str("已完成")
                                } else {
                                    self.ui_str("失败")
                                },
                                12.0,
                                if h.ok { ui.t.ink2 } else { ui.t.bad },
                            )),
                    )
                    .child(
                        div()
                            .w(px(56.))
                            .flex_none()
                            .flex()
                            .justify_end()
                            .child(btn_icon(
                                ui,
                                SharedString::from(format!("rev-{ix}")),
                                I::Folder,
                                14.0,
                                cx.listener(move |this, _, _, cx| reveal(this, cx)),
                            )),
                    );
                body = body.child(row);
            }
        }

        let header = div()
            .flex()
            .items_center()
            .pb(px(8.))
            .border_b(px(1.))
            .border_color(ui.t.line)
            .child(th(ui, &self.ui_str("名称"), 0., false))
            .child(th(ui, &self.ui_str("设备"), 110., false))
            .child(th(ui, &self.ui_str("大小"), 78., true))
            .child(th(ui, &self.ui_str("用时"), 78., true))
            .child(th(ui, &self.ui_str("状态"), 86., false))
            .child(div().w(px(56.)));

        let table_card = card(ui)
            .mt(px(16.))
            .pb(px(6.))
            .child(card_head(ui, "记录", filters))
            .child(header)
            .child(body);

        let mut out = div().flex().flex_col().child(head).child(chart_card);
        if let Some(c) = send_card {
            out = out.child(c);
        }
        out.child(table_card)
    }

    // ---------------- 文字 ----------------

    fn view_text(&mut self, ui: &Ui, cx: &mut Context<Self>) -> Div {
        let head = page_head(
            ui,
            "文字",
            Some(self.ui_str("在设备之间发送纯文本")),
            btn(
                ui,
                "clearTexts",
                self.ui_str("清空记录"),
                BtnKind::Ghost,
                cx.listener(|this, _, _, cx| this.clear_texts(cx)),
            ),
        );

        let send_btn = btn_rich(
            ui,
            "sendText",
            BtnKind::Primary,
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(icon(I::Send, 15.0, ui.t.paper))
                .child(self.ui_str("发送")),
            cx.listener(|this, _, _, cx| this.submit_text(cx)),
        );
        let composer_card = card(ui)
            .child(card_head(
                ui,
                "发送",
                meta(ui, "Ctrl + Enter"),
            ))
            .child(super::kit::area(ui, self.composer.clone(), 150.))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .mt(px(12.))
                    .child(send_btn),
            );

        let sent: Vec<_> = self
            .texts
            .iter()
            .filter(|t| t.side == "pc")
            .take(40)
            .cloned()
            .collect();
        let sent_card = card(ui)
            .mt(px(16.))
            .child(card_head(ui, "已发送", text(ui, self.ui_str("今天"), 11.0, ui.t.ink3)))
            .child(note_list(ui, &sent, self.lang, true, cx));

        let recv: Vec<_> = self
            .texts
            .iter()
            .filter(|t| t.side == "web")
            .take(40)
            .cloned()
            .collect();
        let recv_card = card(ui)
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(120.))
            .child(card_head(ui, "已接收", text(ui, self.ui_str("今天"), 11.0, ui.t.ink3)))
            .child(
                note_list(ui, &recv, self.lang, false, cx)
                    .flex_1()
                    .flex()
                    .flex_col(),
            );

        div()
            .flex()
            .flex_col()
            .child(head)
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .items_stretch()
                    .flex_1()
                    .min_h(px(0.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .child(composer_card)
                            .child(sent_card),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .child(recv_card),
                    ),
            )
    }

    // ---------------- 共享 ----------------

    fn view_shared(&mut self, ui: &Ui, cx: &mut Context<Self>) -> Div {
        let head = page_head(
            ui,
            "共享",
            Some(self.ui_str("浏览器端可见的目录，以及上传文件的保存位置")),
            btn_rich(
                ui,
                "addShare",
                BtnKind::Primary,
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icon(I::Plus, 15.0, ui.t.paper))
                    .child(self.ui_str("添加目录")),
                cx.listener(|this, _, _, cx| this.browse_add_share(cx)),
            ),
        );

        let writable = self.shares.iter().filter(|s| s.writable).count();
        let total: u64 = self.shares.iter().map(|s| s.size).sum();
        let meta_txt = super::i18n::tf(
            self.lang,
            "{n} 个 · {v}",
            &[
                ("n", &self.shares.len().to_string()),
                ("v", &fmt_bytes(total)),
            ],
        );
        let mut rows = div().flex().flex_col();
        if self.shares.is_empty() {
            rows = rows.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .py(px(26.))
                    .gap(px(4.))
                    .child(
                        div()
                            .w(px(40.))
                            .h(px(40.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(11.))
                            .bg(ui.t.raised)
                            .border_1()
                            .border_color(ui.t.line_soft)
                            .mb(px(7.))
                            .child(icon(I::Folder, 20.0, ui.t.ink3)),
                    )
                    .child(text_w(
                        ui,
                        self.ui_str("还没有共享目录"),
                        13.0,
                        ui.t.ink2,
                        FontWeight::MEDIUM,
                    ))
                    .child(
                        text(
                            ui,
                            self.ui_str("添加一个文件夹，浏览器端才能看到里面的内容。"),
                            12.0,
                            ui.t.ink3,
                        )
                        .max_w(px(300.)),
                    )
                    .child(
                        btn(
                            ui,
                            "shareEmptyAdd",
                            self.ui_str("添加目录"),
                            BtnKind::Small,
                            cx.listener(|this, _, _, cx| this.browse_add_share(cx)),
                        )
                        .mt(px(10.)),
                    ),
            );
        } else {
            for (ix, s) in self.shares.clone().into_iter().enumerate() {
                let sid = s.id.clone();
                let path = s.path.clone();
                let row = div()
                    .flex()
                    .items_center()
                    .h(px(48.))
                    .border_b(px(1.))
                    .border_color(ui.t.line_soft)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(icon(I::Folder, 15.0, ui.t.ink3))
                            .child(mono(ui, s.path.clone(), 12.5, ui.t.ink).truncate()),
                    )
                    .child(
                        div()
                            .w(px(76.))
                            .flex_none()
                            .pl(px(12.))
                            .child(tag(
                                ui,
                                if s.writable {
                                    "可写"
                                } else {
                                    "只读"
                                },
                                s.writable,
                            )),
                    )
                    .child(
                        div()
                            .w(px(92.))
                            .flex_none()
                            .flex()
                            .justify_end()
                            .child(mono(
                                ui,
                                if s.count == 0 {
                                    "—".into()
                                } else {
                                    s.count.to_string()
                                },
                                11.5,
                                ui.t.ink2,
                            )),
                    )
                    .child(
                        div()
                            .w(px(104.))
                            .flex_none()
                            .flex()
                            .justify_end()
                            .child(mono(
                                ui,
                                if s.size == 0 {
                                    "—".into()
                                } else {
                                    fmt_bytes(s.size)
                                },
                                11.5,
                                ui.t.ink2,
                            )),
                    )
                    .child(
                        div()
                            .w(px(120.))
                            .flex_none()
                            .pl(px(16.))
                            .child(mono(ui, clock(self.lang, s.mtime), 11.5, ui.t.ink3)),
                    )
                    .child(
                        div()
                            .w(px(64.))
                            .flex_none()
                            .flex()
                            .justify_end()
                            .gap(px(2.))
                            .child(btn_icon(
                                ui,
                                SharedString::from(format!("showShare-{ix}")),
                                I::External,
                                14.0,
                                cx.listener(move |this, _, _, cx| this.reveal(path.clone(), cx)),
                            ))
                            .child(btn_icon(
                                ui,
                                SharedString::new(
                                    format!("delShare-{ix}"),
                                ),
                                I::X,
                                14.0,
                                cx.listener(move |this, _, _, cx| {
                                    this.remove_share(sid.clone(), cx)
                                }),
                            )),
                    );
                rows = rows.child(row);
            }
        }

        let header = div()
            .flex()
            .items_center()
            .pb(px(8.))
            .border_b(px(1.))
            .border_color(ui.t.line)
            .child(th(ui, &self.ui_str("路径"), 0., false))
            .child(th(ui, &self.ui_str("权限"), 76., false).pl(px(12.)))
            .child(th(ui, &self.ui_str("文件"), 92., true))
            .child(th(ui, &self.ui_str("大小"), 104., true))
            .child(th(ui, &self.ui_str("修改时间"), 120., false).pl(px(16.)))
            .child(div().w(px(64.)));

        let share_card = card(ui)
            .pb(px(8.))
            .child(card_head(ui, "共享目录", meta(ui, meta_txt)))
            .child(
                text(
                    ui,
                    self.ui_str("浏览器端只列出这里添加的目录，其他位置不可见。可写目录允许上传、新建文件夹与删除。"),
                    12.0,
                    ui.t.ink3,
                )
                .mb(px(12.)),
            )
            .child(header)
            .child(rows);

        let free_space = if self.cfg.free_space.is_empty() {
            "—".to_string()
        } else {
            self.cfg.free_space.clone()
        };
        let overwrite_label = match self.cfg.overwrite.as_str() {
            "overwrite" => self.ui_str("覆盖"),
            "skip" => self.ui_str("跳过"),
            _ => self.ui_str("保留两者（追加序号）"),
        };
        let recv_card = card(ui)
            .child(card_head(
                ui,
                "接收位置",
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(btn(
                        ui,
                        "openRecv",
                        self.ui_str("打开"),
                        BtnKind::SmallGhost,
                        cx.listener(|this, _, _, cx| this.reveal(this.cfg.recv_dir.clone(), cx)),
                    ))
                    .child(btn(
                        ui,
                        "pickRecv",
                        self.ui_str("更改"),
                        BtnKind::SmallGhost,
                        cx.listener(|this, _, _, cx| this.pick_recv(cx)),
                    )),
            ))
            .child(
                text(ui, self.ui_str("浏览器上传的文件保存到这里。"), 12.0, ui.t.ink3)
                    .mb(px(12.)),
            )
            .child(path_box(ui, self.cfg.recv_dir.clone()))
            .child(
                div()
                    .mt(px(10.))
                    .child(kv(ui, &self.ui_str("可用空间"), &free_space))
                    .child(kv(ui, &self.ui_str("重名文件"), &overwrite_label))
                    .child(kv(
                        ui,
                        &self.ui_str("完整性校验"),
                        if self.cfg.verify {
                            "SHA-256".to_string()
                        } else {
                            self.ui_str("关闭")
                        },
                    )),
            );

        let perm_meta = super::i18n::tf(
            self.lang,
            "{n} 个目录 · {m} 可写",
            &[
                ("n", &self.shares.len().to_string()),
                ("m", &writable.to_string()),
            ],
        );
        let max_file = self.cfg.max_file_gb;
        let perm_card = card(ui)
            .child(card_head(ui, "浏览器端权限", meta(ui, perm_meta)))
            .child(text(ui, self.ui_str("对上述共享目录生效。"), 12.0, ui.t.ink3).mb(px(8.)))
            .child(perm_row(
                ui,
                "上传到可写目录",
                switch(ui, "swUpload", self.cfg.allow_upload, cx.listener(
                    move |this, _, _, cx| {
                        let v = !this.cfg.allow_upload;
                        this.save(serde_json::json!({ "allowUpload": v }), cx);
                    },
                )),
            ))
            .child(perm_row(
                ui,
                "删除文件",
                switch(ui, "swDelete", self.cfg.allow_delete, cx.listener(
                    move |this, _, _, cx| {
                        let v = !this.cfg.allow_delete;
                        this.save(serde_json::json!({ "allowDelete": v }), cx);
                    },
                )),
            ))
            .child(perm_row(
                ui,
                "新建文件夹",
                switch(ui, "swMkdir", self.cfg.allow_mkdir, cx.listener(
                    move |this, _, _, cx| {
                        let v = !this.cfg.allow_mkdir;
                        this.save(serde_json::json!({ "allowMkdir": v }), cx);
                    },
                )),
            ))
            .child(perm_row(
                ui,
                "单文件上限",
                select_box(
                    ui,
                    "maxFile",
                    &if max_file == 0 {
                        self.ui_str("不限")
                    } else {
                        format!("{} GB", max_file)
                    },
                    cx.listener(move |this, _, _, cx| {
                        let next = next_val(max_file, &[4, 16, 0]);
                        this.save(serde_json::json!({ "maxFileGb": next }), cx);
                    }),
                ),
            ));

        let keep_label = if self.cfg.keep_days == 0 {
            self.ui_str("永久")
        } else {
            super::i18n::tf(
                self.lang,
                "{n} 天",
                &[("n", &self.cfg.keep_days.to_string())],
            )
        };
        let cap_label = if self.cfg.cap_gb == 0 {
            self.ui_str("不限")
        } else {
            format!("{} GB", self.cfg.cap_gb)
        };
        let outbox_bytes = fmt_bytes(self.cfg.outbox_bytes);
        let outbox_card = card(ui)
            .mt(px(16.))
            .child(card_head(
                ui,
                "发送暂存",
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(btn(
                        ui,
                        "changeOutbox",
                        self.ui_str("更改"),
                        BtnKind::SmallGhost,
                        cx.listener(|this, _, _, cx| this.pick_outbox(cx)),
                    ))
                    .child(btn(
                        ui,
                        "openOutbox",
                        self.ui_str("打开目录"),
                        BtnKind::SmallGhost,
                        cx.listener(|this, _, _, cx| this.reveal(this.cfg.outbox_dir.clone(), cx)),
                    ))
                    .child(btn(
                        ui,
                        "clearOutbox",
                        self.ui_str("清空"),
                        BtnKind::SmallGhost,
                        cx.listener(|this, _, _, cx| this.clear_outbox(cx)),
                    )),
            ))
            .child(
                text(
                    ui,
                    self.ui_str("「发送文件」选中的文件暂存于此，浏览器端「刚共享」可见。"),
                    12.0,
                    ui.t.ink3,
                )
                .mb(px(12.)),
            )
            .child(path_box(ui, self.cfg.outbox_dir.clone()))
            .child(
                div()
                    .flex()
                    .gap(px(32.))
                    .mt(px(14.))
                    .child(stat(ui, &self.ui_str("保留"), &keep_label))
                    .child(stat(ui, &self.ui_str("当前占用"), &outbox_bytes))
                    .child(stat(ui, &self.ui_str("上限"), &cap_label))
                    .child(stat(ui, &self.ui_str("过期"), &self.ui_str("自动清理"))),
            );

        div()
            .flex()
            .flex_col()
            .child(head)
            .child(share_card)
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .mt(px(16.))
                    .items_start()
                    .child(div().flex_1().min_w(px(0.)).child(recv_card))
                    .child(div().flex_1().min_w(px(0.)).child(perm_card)),
            )
            .child(outbox_card)
    }

    // ---------------- 设置 ----------------

    fn view_settings(&mut self, ui: &Ui, cx: &mut Context<Self>) -> Div {
        let head = page_head(ui, "设置", None, div());

        let mode = self.mode;
        let theme_entity = cx.entity().clone();
        let theme_seg = segment(
            ui,
            "themeSeg",
            vec![
                (self.ui_str("跟随系统"), mode == ThemeMode::System),
                (self.ui_str("浅色"), mode == ThemeMode::Light),
                (self.ui_str("深色"), mode == ThemeMode::Dark),
            ],
            move |ix, _, _, cx| {
                let m = match ix {
                    1 => ThemeMode::Light,
                    2 => ThemeMode::Dark,
                    _ => ThemeMode::System,
                };
                theme_entity.update(cx, |this, cx| this.apply_theme(m, cx));
            },
        );
        let lang = self.lang;
        let lang_entity = cx.entity().clone();
        let lang_seg = segment(
            ui,
            "langSeg",
            vec![
                ("中文".to_string(), lang == super::i18n::Lang::Zh),
                ("English".to_string(), lang == super::i18n::Lang::En),
            ],
            move |ix, _, _, cx| {
                lang_entity.update(cx, |this, cx| {
                    this.apply_lang(
                        if ix == 1 {
                            super::i18n::Lang::En
                        } else {
                            super::i18n::Lang::Zh
                        },
                        cx,
                    )
                });
            },
        );
        let appearance = set_group(
            ui,
            "外观",
            vec![
                set_row(ui, "主题", None, theme_seg),
                set_row(ui, "语言", None, lang_seg),
            ],
        );

        let online = self.cfg.online;
        let general = set_group(
            ui,
            "常规",
            vec![
                set_row(
                    ui,
                    "设备名称",
                    Some(self.ui_str("显示在连接页与浏览器端顶部，回车确认")),
                    field(ui, self.device_input.clone(), 224., 32.),
                ),
                set_row(
                    ui,
                    "启动时开启服务",
                    None,
                    switch(ui, "swAutostart", self.cfg.autostart, cx.listener(
                        move |this, _, _, cx| {
                            let v = !this.cfg.autostart;
                            this.save(serde_json::json!({ "autostart": v }), cx);
                        },
                    )),
                ),
                set_row(
                    ui,
                    "服务状态",
                    Some(self.ui_str("关闭后其他设备无法连接，本机界面仍可用")),
                    btn(
                        ui,
                        "svcToggle",
                        if online {
                            self.ui_str("停止服务")
                        } else {
                            self.ui_str("开启服务")
                        },
                        BtnKind::Small,
                        cx.listener(move |this, _, _, cx| this.toggle_service(!online, cx)),
                    ),
                ),
                set_row(
                    ui,
                    "关闭窗口后驻留托盘",
                    None,
                    switch(ui, "swTray", self.cfg.tray, cx.listener(move |this, _, _, cx| {
                        let v = !this.cfg.tray;
                        this.save(serde_json::json!({ "tray": v }), cx);
                    })),
                ),
                set_row(
                    ui,
                    "传输完成通知",
                    Some(self.ui_str("收发完成后在系统通知区提示文件名与来源设备")),
                    switch(ui, "swNotify", self.cfg.notify, cx.listener(
                        move |this, _, _, cx| {
                            let v = !this.cfg.notify;
                            this.save(serde_json::json!({ "notify": v }), cx);
                        },
                    )),
                ),
            ],
        );

        let lan = if self.accent_url().is_empty() {
            "—".to_string()
        } else {
            format!("{}:{}", self.cfg.lan_ip, self.cfg.port)
        };
        let network = set_group(
            ui,
            "网络",
            vec![
                set_row(
                    ui,
                    "监听端口",
                    Some(self.ui_str("端口范围 1024–65535，回车确认")),
                    field(ui, self.port_input.clone(), 104., 32.),
                ),
                set_row(
                    ui,
                    "本机地址",
                    None,
                    mono(ui, lan, 12.0, ui.t.ink3)
                        .truncate()
                        .max_w(px(280.)),
                ),
                set_row(
                    ui,
                    "端口被占用时自动选择空闲端口",
                    None,
                    switch(ui, "swFreePort", self.cfg.auto_free_port, cx.listener(
                        move |this, _, _, cx| {
                            let v = !this.cfg.auto_free_port;
                            this.save(serde_json::json!({ "autoFreePort": v }), cx);
                        },
                    )),
                ),
            ],
        );

        let ttl = self.cfg.pair_ttl;
        let tries = self.cfg.pair_tries;
        let idle = self.cfg.idle_timeout;
        let security = set_group(
            ui,
            "安全",
            vec![
                set_row(
                    ui,
                    "配对码有效期",
                    None,
                    select_box(
                        ui,
                        "pairTtl",
                        &super::i18n::tf(
                            self.lang,
                            "{n} 分钟",
                            &[("n", &ttl.to_string())],
                        ),
                        cx.listener(move |this, _, _, cx| {
                            let next = next_val(ttl, &[5, 10, 30]);
                            this.save(serde_json::json!({ "pairTtl": next }), cx);
                        }),
                    ),
                ),
                set_row(
                    ui,
                    "配对码错误上限",
                    Some(self.ui_str("超限后当前配对码作废，需刷新")),
                    select_box(
                        ui,
                        "pairTries",
                        &super::i18n::tf(
                            self.lang,
                            "{n} 次",
                            &[("n", &tries.to_string())],
                        ),
                        cx.listener(move |this, _, _, cx| {
                            let next = next_val(tries, &[5, 3, 10]);
                            this.save(serde_json::json!({ "pairTries": next }), cx);
                        }),
                    ),
                ),
                set_row(
                    ui,
                    "空闲会话超时",
                    None,
                    select_box(
                        ui,
                        "idleTimeout",
                        &if idle == 0 {
                            self.ui_str("不超时")
                        } else {
                            super::i18n::tf(
                                self.lang,
                                "{n} 分钟",
                                &[("n", &idle.to_string())],
                            )
                        },
                        cx.listener(move |this, _, _, cx| {
                            let next = next_val(idle, &[30, 10, 0]);
                            this.save(serde_json::json!({ "idleTimeout": next }), cx);
                        }),
                    ),
                ),
                set_row(
                    ui,
                    "全部会话",
                    None,
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(mono(
                            ui,
                            super::i18n::devices(self.lang, self.devices.len()),
                            11.5,
                            ui.t.ink3,
                        ))
                        .child(btn(
                            ui,
                            "kickAll",
                            self.ui_str("断开全部"),
                            BtnKind::SmallDanger,
                            cx.listener(|this, _, _, cx| this.kick_all(cx)),
                        )),
                ),
            ],
        );

        let keep = self.cfg.keep_days;
        let cap = self.cfg.cap_gb;
        let storage = set_group(
            ui,
            "存储",
            vec![
                set_row(
                    ui,
                    "数据目录",
                    Some(self.ui_str("配置、传输历史与日志，位于程序目录内")),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            mono(ui, self.cfg.data_dir.clone(), 11.5, ui.t.ink3)
                                .truncate()
                                .max_w(px(260.)),
                        )
                        .child(btn(
                            ui,
                            "revealData",
                            self.ui_str("打开"),
                            BtnKind::Small,
                            cx.listener(|this, _, _, cx| {
                                this.reveal(this.cfg.data_dir.clone(), cx)
                            }),
                        )),
                ),
                set_row(
                    ui,
                    "发送暂存",
                    Some(self.ui_str("默认在程序目录内，可改到其他磁盘")),
                    field(ui, self.outbox_input.clone(), 260., 32.),
                ),
                set_row(
                    ui,
                    "暂存保留",
                    Some(self.ui_str("到期后删除，浏览器端不再显示")),
                    select_box(
                        ui,
                        "keepDays",
                        &if keep == 0 {
                            self.ui_str("永久")
                        } else {
                            super::i18n::tf(self.lang, "{n} 天", &[("n", &keep.to_string())])
                        },
                        cx.listener(move |this, _, _, cx| {
                            let next = next_val(keep, &[1, 3, 7, 30, 0]);
                            this.save(serde_json::json!({ "keepDays": next }), cx);
                        }),
                    ),
                ),
                set_row(
                    ui,
                    "暂存上限",
                    Some(self.ui_str("超出后删除最旧的文件")),
                    select_box(
                        ui,
                        "capGb",
                        &if cap == 0 {
                            self.ui_str("不限")
                        } else {
                            format!("{} GB", cap)
                        },
                        cx.listener(move |this, _, _, cx| {
                            let next = next_val(cap, &[10, 20, 50, 0]);
                            this.save(serde_json::json!({ "capGb": next }), cx);
                        }),
                    ),
                ),
            ],
        )
        .child(
            div().pt(px(9.)).child(text(
                ui,
                self.ui_str("程序目录不可写时（例如安装在 Program Files），数据与暂存改用 %APPDATA%\\Relay。"),
                11.5,
                ui.t.ink3,
            )),
        );

        let overwrite = self.cfg.overwrite.clone();
        let recv = self.cfg.recv_dir.clone();
        let verify = self.cfg.verify;
        let receiving = set_group(
            ui,
            "接收",
            vec![
                set_row(
                    ui,
                    "接收位置",
                    None,
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            mono(ui, recv, 11.5, ui.t.ink3)
                                .truncate()
                                .max_w(px(260.)),
                        )
                        .child(btn(
                            ui,
                            "pickRecv2",
                            self.ui_str("更改"),
                            BtnKind::Small,
                            cx.listener(|this, _, _, cx| this.pick_recv(cx)),
                        )),
                ),
                set_row(
                    ui,
                    "重名文件",
                    None,
                    select_box(
                        ui,
                        "overwrite",
                        &match overwrite.as_str() {
                            "overwrite" => self.ui_str("覆盖"),
                            "skip" => self.ui_str("跳过"),
                            _ => self.ui_str("保留两者"),
                        },
                        cx.listener(move |this, _, _, cx| {
                            let next = match overwrite.as_str() {
                                "suffix" => "overwrite",
                                "overwrite" => "skip",
                                _ => "suffix",
                            };
                            this.save(serde_json::json!({ "overwrite": next }), cx);
                        }),
                    ),
                ),
                set_row(
                    ui,
                    "传输后校验",
                    Some(self.ui_str("SHA-256，校验失败的文件会被丢弃")),
                    switch(ui, "swVerify", verify, cx.listener(move |this, _, _, cx| {
                        let v = !this.cfg.verify;
                        this.save(serde_json::json!({ "verify": v }), cx);
                    })),
                ),
            ],
        );

        let about_row = div()
            .id("gotoAbout")
            .flex()
            .items_center()
            .justify_between()
            .gap(px(24.))
            .min_h(px(50.))
            .px(px(10.))
            .mx(px(-10.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(|s| s.bg(ui.t.raised))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(text(ui, self.ui_str("关于 Relay"), 13.5, ui.t.ink))
                    .child(text(
                        ui,
                        super::i18n::tf(
                            self.lang,
                            "版本 {v}",
                            &[("v", &self.cfg.version)],
                        ),
                        11.5,
                        ui.t.ink3,
                    )),
            )
            .child(icon(I::ChevR, 16.0, ui.t.ink3))
            .on_click(cx.listener(|this, _, _, cx| this.set_view(View::About, cx)));
        let about = set_group(ui, "关于", vec![about_row]);

        div()
            .flex()
            .flex_col()
            .child(head)
            .child(
                div()
                    .max_w(px(720.))
                    .flex()
                    .flex_col()
                    .child(appearance)
                    .child(general)
                    .child(network)
                    .child(security)
                    .child(storage)
                    .child(receiving)
                    .child(about),
            )
    }

    // ---------------- 关于 ----------------

    fn view_about(&mut self, ui: &Ui, cx: &mut Context<Self>) -> Div {
        let head = page_head(
            ui,
            "关于",
            None,
            btn_rich(
                ui,
                "backSettings",
                BtnKind::Ghost,
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icon(I::ChevL, 15.0, ui.t.ink2))
                    .child(self.ui_str("设置")),
                cx.listener(|this, _, _, cx| this.set_view(View::Settings, cx)),
            ),
        );

        let about_head = div()
            .flex()
            .items_start()
            .gap(px(14.))
            .pb(px(18.))
            .border_b(px(1.))
            .border_color(ui.t.line_soft)
            .child(
                div()
                    .w(px(44.))
                    .h(px(44.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(11.))
                    .bg(ui.t.accent_soft)
                    .child(brand(26.0, ui.t.accent_ink)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(text_w(
                        ui,
                        "Relay",
                        19.0,
                        ui.t.ink,
                        FontWeight::MEDIUM,
                    ))
                    .child(mono(
                        ui,
                        super::i18n::tf(
                            self.lang,
                            "版本 {v}",
                            &[("v", &self.cfg.version)],
                        ),
                        11.5,
                        ui.t.ink3,
                    )),
            );

        let grid = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .py(px(16.))
            .child(about_kv(ui, &self.ui_str("平台"), "Windows 11 / 10 · x64"))
            .child(about_kv(ui, &self.ui_str("构建目标"), "x86_64-pc-windows-msvc"))
            .child(about_kv(ui, &self.ui_str("运行时"), "Rust 1.100"))
            .child(about_kv(ui, &self.ui_str("许可"), "MIT"));

        let comps = [
            ("axum", "0.8", "MIT"),
            ("tokio", "1", "MIT"),
            ("tower-http", "0.6", "MIT"),
            ("serde", "1", "MIT / Apache-2.0"),
            ("uuid", "1", "Apache-2.0"),
            ("sha2", "0.11", "MIT / Apache-2.0"),
            ("qrcode", "0.14", "MIT / Apache-2.0"),
            ("rand", "0.8", "MIT / Apache-2.0"),
            ("rust-embed", "8", "MIT"),
            ("gpui", "0.3", "Apache-2.0"),
            ("tray-icon", "0.21", "MIT / Apache-2.0"),
            ("windows", "0.58", "MIT / Apache-2.0"),
            ("Lucide", "0.468", "ISC"),
        ];
        let mut lic = div().flex().flex_col();
        for (name, ver, license) in comps {
            lic = lic.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(40.))
                    .border_b(px(1.))
                    .border_color(ui.t.line_soft)
                    .child(text(ui, name, 13.0, ui.t.ink))
                    .child(mono(ui, ver, 11.5, ui.t.ink3))
                    .child(
                        div()
                            .ml_auto()
                            .child(tag(ui, license, false)),
                    ),
            );
        }

        let fonts = [
            ("Space Grotesk", "400–700", "OFL-1.1"),
            ("Lora", "400 / 600", "OFL-1.1"),
            ("JetBrains Mono", "400", "OFL-1.1"),
            ("Noto Sans SC", "可变字重", "OFL-1.1"),
            ("Noto Serif SC", "400", "OFL-1.1"),
        ];
        let mut fl = div().flex().flex_col();
        for (name, ver, license) in fonts {
            fl = fl.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(40.))
                    .border_b(px(1.))
                    .border_color(ui.t.line_soft)
                    .child(text(ui, name, 13.0, ui.t.ink))
                    .child(mono(ui, ver, 11.5, ui.t.ink3))
                    .child(
                        div()
                            .ml_auto()
                            .child(tag(ui, license, false)),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .child(head)
            .child(
                div()
                    .max_w(px(720.))
                    .flex()
                    .flex_col()
                    .child(about_head)
                    .child(grid)
                    .child(sec_title(ui, "开源组件"))
                    .child(lic)
                    .child(sec_title(ui, "字体"))
                    .child(fl),
            )
    }
}

impl gpui::Render for RelayApp {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if !self.loaded {
            self.load_all(cx);
        }
        let ui = self.ui(window);
        let width = f32::from(window.viewport_size().width);
        let collapsed = width < 1040.;
        // 保证主题/语言第一次加载后立刻生效。
        let root = div()
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .bg(ui.t.paper)
            .text_color(ui.t.ink)
            .font(theme::sans(FontWeight::NORMAL))
            .text_size(px(13.))
            .child(self.titlebar(&ui, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .child(self.side(&ui, collapsed, cx))
                    .child(self.main(&ui, width, cx)),
            );
        let toast_el = self
            .toast
            .as_ref()
            .map(|(msg, _)| toast(&ui, msg).into_any_element());
        root.when_some(toast_el, |d, t| d.child(t))
    }
}

// ---------------- 小部件 ----------------

fn wc(ui: &Ui, area: WindowControlArea, id: &'static str, child: impl IntoElement) -> gpui::Stateful<Div> {
    let close = matches!(area, WindowControlArea::Close);
    div()
        .id(id)
        .w(px(46.))
        .h(px(40.))
        .flex()
        .items_center()
        .justify_center()
        .window_control_area(area)
        .when(close, |d| {
            d.hover(|s| s.bg(ui.t.close_hover))
        })
        .when(!close, |d| d.hover(|s| s.bg(ui.t.raised)))
        .child(child)
}

fn wc_min(ui: &Ui) -> Div {
    div().w(px(10.)).h(px(1.)).bg(ui.t.ink2)
}

fn wc_max(ui: &Ui) -> Div {
    div()
        .w(px(9.))
        .h(px(9.))
        .border_1()
        .border_color(ui.t.ink2)
        .rounded(px(1.))
}

fn wc_close(ui: &Ui) -> Div {
    div().child(icon(I::X, 12.0, ui.t.ink2))
}

fn link_btn(
    ui: &Ui,
    id: impl Into<gpui::ElementId>,
    ic: I,
    label: &str,
    f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(3.))
        .cursor_pointer()
        .hover(|s| s.opacity(0.85))
        .child(icon(ic, 13.0, ui.t.ink3))
        .child(text(ui, label.to_string(), 12.0, ui.t.ink2))
        .on_click(f)
}

fn send_row_running(
    ui: &Ui,
    t: &SendTask,
    cx: &mut Context<RelayApp>,
    compact: bool,
) -> Div {
    let pct = if t.size == 0 {
        0.
    } else {
        (t.sent as f64 / t.size as f64 * 100.).min(100.)
    };
    let speed = if t.speed > 0. {
        format!("{}/s · ", fmt_bytes(t.speed as u64))
    } else {
        String::new()
    };
    let left = if t.speed > 0. {
        let rest = t.size.saturating_sub(t.sent);
        super::i18n::tf(
            super::i18n::Lang::Zh,
            "{n} 秒",
            &[("n", &((rest as f64 / t.speed).ceil() as u64).to_string())],
        )
    } else {
        "—".into()
    };
    let id = t.id;
    let top = div()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(16.))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(icon(I::Up, 14.0, ui.t.ink3))
                        .child(text(ui, t.name.clone(), 13.0, ui.t.ink).truncate()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .mt(px(2.))
                        .child(text(ui, ui.tx("发送 · 暂存"), 11.5, ui.t.ink3))
                        .child(text(
                            ui,
                            format!("{} / {}", fmt_bytes(t.sent), fmt_bytes(t.size)),
                            11.5,
                            ui.t.ink3,
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(mono(ui, format!("{}{}", speed, left), 11.5, ui.t.ink3))
                .child(btn_icon(
                    ui,
                    SharedString::from(format!("cancel-{id}")),
                    I::X,
                    14.0,
                    cx.listener(move |this, _, _, cx| this.cancel_send(id, cx)),
                )),
        );
    let bar = div()
        .w_full()
        .mt(px(6.))
        .h(px(3.))
        .rounded(px(2.))
        .bg(ui.t.raised)
        .child(
            div()
                .h(px(3.))
                .w(px(pct as f32 / 100. * if compact { 0.0 } else { 0.0 }))
                .bg(ui.t.accent),
        );
    let _ = bar;
    div()
        .py(px(8.))
        .when(!compact, |d| d.border_b(px(1.)).border_color(ui.t.line_soft))
        .child(top)
        .child(
            div()
                .w_full()
                .mt(px(6.))
                .h(px(3.))
                .rounded(px(2.))
                .bg(ui.t.raised)
                .child(progress_fill(ui, pct)),
        )
}

fn progress_fill(ui: &Ui, pct: f64) -> Div {
    // 百分比宽度依赖父级；用 flex_1 内的相对量近似。
    let grow = (pct / 100.) as f32;
    let _ = grow;
    div().h(px(3.)).w(gpui::relative((pct / 100.) as f32)).bg(ui.t.accent).rounded(px(2.))
}

fn send_row_done(
    ui: &Ui,
    t: &SendTask,
    keep: u32,
    lang: super::i18n::Lang,
) -> Div {
    div()
        .py(px(8.))
        .border_b(px(1.))
        .border_color(ui.t.line_soft)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .child(icon(I::Up, 14.0, ui.t.ink3))
                                .child(text(ui, t.name.clone(), 13.0, ui.t.ink).truncate()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .mt(px(2.))
                                .child(text(
                                    ui,
                                    super::i18n::tf(
                                        lang,
                                        "暂存 · {n} 天",
                                        &[("n", &keep.max(1).to_string())],
                                    ),
                                    11.5,
                                    ui.t.ink3,
                                ))
                                .child(text(ui, fmt_bytes(t.size), 11.5, ui.t.ink3))
                                .child(text(ui, super::i18n::t(lang, "已共享"), 11.5, ui.t.ink3)),
                        ),
                )
                .child(text(
                    ui,
                    if t.failed {
                        super::i18n::t(lang, "失败")
                    } else {
                        super::i18n::t(lang, "已完成")
                    },
                    11.0,
                    if t.failed { ui.t.bad } else { ui.t.accent_ink },
                )),
        )
        .child(
            div()
                .w_full()
                .mt(px(6.))
                .h(px(3.))
                .rounded(px(2.))
                .bg(ui.t.raised)
                .child(
                    div()
                        .h(px(3.))
                        .w_full()
                        .bg(if t.failed { ui.t.bad } else { ui.t.good })
                        .rounded(px(2.)),
                ),
        )
}

fn note_list(
    ui: &Ui,
    items: &[super::app::TextItem],
    lang: super::i18n::Lang,
    sent: bool,
    cx: &mut Context<RelayApp>,
) -> Div {
    let mut list = div().flex().flex_col();
    if items.is_empty() {
        return list.child(
            div()
                .py(px(14.))
                .child(text(
                    ui,
                    if sent {
                        super::i18n::t(lang, "还没有发出内容")
                    } else {
                        super::i18n::t(lang, "还没有收到内容")
                    },
                    14.0,
                    ui.t.ink3,
                )),
        );
    }
    for (ix, t) in items.iter().enumerate() {
        let id_copy = t.id.clone();
        let id_del = t.id.clone();
        let row = div()
            .py(px(11.))
            .when(ix > 0, |d| {
                d.border_t(px(1.)).border_color(ui.t.line_soft)
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(serif(ui, t.body.clone(), 14.0, ui.t.ink))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(mono(
                                ui,
                                format!(
                                    "{} · {}",
                                    super::i18n::tm(lang, &t.from),
                                    clock(lang, t.at)
                                ),
                                11.5,
                                ui.t.ink3,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(2.))
                                    .child(btn_icon(
                                        ui,
                                        SharedString::from(format!("copy-{ix}")),
                                        I::Copy,
                                        14.0,
                                        cx.listener(move |this, _, _, cx| {
                                            this.copy_text(&id_copy, cx)
                                        }),
                                    ))
                                    .child(btn_icon(
                                        ui,
                                        SharedString::from(format!("delnote-{ix}")),
                                        I::Trash,
                                        14.0,
                                        cx.listener(move |this, _, _, cx| {
                                            this.delete_text(id_del.clone(), cx)
                                        }),
                                    )),
                            ),
                    ),
            );
        list = list.child(row);
    }
    list
}

fn th(ui: &Ui, label: &str, width: f32, right: bool) -> Div {
    let d = div()
        .when(width <= 0., |d| d.flex_1().min_w(px(0.)))
        .when(width > 0., |d| d.w(px(width)).flex_none())
        .when(right, |d| d.flex().justify_end())
        .child(text_w(ui, label.to_string(), 10.5, ui.t.ink3, FontWeight::MEDIUM));
    d
}

fn path_box(ui: &Ui, p: String) -> Div {
    div()
        .h(px(36.))
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .rounded(px(8.))
        .bg(ui.t.raised)
        .border_1()
        .border_color(ui.t.line_soft)
        .child(icon(I::Folder, 15.0, ui.t.ink3))
        .child(mono(ui, p, 11.5, ui.t.ink).truncate().flex_1())
}

fn kv(ui: &Ui, k: &str, v: impl AsRef<str>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .h(px(34.))
        .border_b(px(1.))
        .border_color(ui.t.line_soft)
        .child(text(ui, k.to_string(), 12.5, ui.t.ink2))
        .child(mono(ui, v.as_ref().to_string(), 11.5, ui.t.ink3))
}

fn stat(ui: &Ui, k: &str, v: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(text(ui, k.to_string(), 11.0, ui.t.ink3))
        .child(mono(ui, v.to_string(), 12.5, ui.t.ink2))
}

fn perm_row(ui: &Ui, title: &str, ctl: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .min_h(px(48.))
        .border_b(px(1.))
        .border_color(ui.t.line_soft)
        .child(text(ui, ui.tx(title), 13.0, ui.t.ink))
        .child(div().flex().items_center().child(ctl))
}

fn set_group(ui: &Ui, title: &str, rows: Vec<impl IntoElement>) -> Div {
    let mut body = div().flex().flex_col().border_t(px(1.)).border_color(ui.t.line);
    for r in rows {
        body = body.child(r);
    }
    div()
        .mb(px(22.))
        .flex()
        .flex_col()
        .child(
            text(ui, ui.tx(title), 12.0, ui.t.ink3)
                .mb(px(8.)),
        )
        .child(body)
}

fn set_row(ui: &Ui, title: &str, desc: Option<String>, ctl: impl IntoElement) -> Div {
    let left = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .child(text(ui, ui.tx(title), 13.5, ui.t.ink))
        .when_some(desc, |d, s| {
            d.child(text(ui, s, 11.5, ui.t.ink3).mt(px(1.)))
        });
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(24.))
        .min_h(px(50.))
        .py(px(8.))
        .border_b(px(1.))
        .border_color(ui.t.line_soft)
        .child(left)
        .child(div().flex().items_center().gap(px(8.)).flex_none().child(ctl))
}

fn about_kv(ui: &Ui, k: &str, v: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .child(div().w(px(132.)).flex_none().child(text(ui, k.to_string(), 12.5, ui.t.ink3)))
        .child(mono(ui, v.to_string(), 11.5, ui.t.ink2))
}

fn sec_title(ui: &Ui, title: &str) -> Div {
    div()
        .pt(px(18.))
        .pb(px(2.))
        .border_t(px(1.))
        .border_color(ui.t.line_soft)
        .child(text_w(
            ui,
            ui.tx(title),
            12.0,
            ui.t.ink3,
            FontWeight::MEDIUM,
        ))
}

fn next_val<T: PartialEq + Copy>(cur: T, opts: &[T]) -> T {
    let ix = opts.iter().position(|v| *v == cur).unwrap_or(0);
    opts[(ix + 1) % opts.len()]
}
