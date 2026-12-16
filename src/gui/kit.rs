//! 通用控件：按钮、卡片、开关、分段、标签、下拉、提示。

use gpui::prelude::*;
use gpui::{
    div, px, AnyElement, App, ClickEvent, Div, ElementId, Entity, FontWeight, Hsla, IntoElement,
    SharedString, Stateful, Window,
};

use super::i18n::{t, Lang};
use super::icons::I;
use super::text_input::{InputStyle, TextInput};
use super::theme::{self, Theme};

#[derive(Clone, Copy)]
pub struct Ui {
    pub t: Theme,
    pub lang: Lang,
}

impl Ui {
    pub fn new(t: Theme, lang: Lang) -> Ui {
        Ui { t, lang }
    }

    pub fn tx(&self, zh: &str) -> String {
        t(self.lang, zh)
    }
}

pub fn text(ui: &Ui, s: impl Into<SharedString>, size: f32, color: Hsla) -> Div {
    text_w(ui, s, size, color, FontWeight::NORMAL)
}

pub fn text_w(
    ui: &Ui,
    s: impl Into<SharedString>,
    size: f32,
    color: Hsla,
    weight: FontWeight,
) -> Div {
    div()
        .font(theme::sans(weight))
        .text_size(px(size))
        .line_height(theme::lh(size, 1.55))
        .text_color(color)
        .child(s.into())
}

pub fn mono(ui: &Ui, s: impl Into<SharedString>, size: f32, color: Hsla) -> Div {
    div()
        .font(theme::mono(FontWeight::NORMAL))
        .text_size(px(size))
        .line_height(theme::lh(size, 1.55))
        .text_color(color)
        .child(s.into())
}

pub fn serif(ui: &Ui, s: impl Into<SharedString>, size: f32, color: Hsla) -> Div {
    div()
        .font(theme::serif(FontWeight::NORMAL))
        .text_size(px(size))
        .line_height(theme::lh(size, 1.62))
        .text_color(color)
        .child(s.into())
}

pub fn card(ui: &Ui) -> Div {
    div()
        .py(px(16.))
        .px(px(18.))
        .bg(ui.t.card)
        .border_1()
        .border_color(ui.t.line)
        .rounded(px(13.))
}

pub fn card_pad(ui: &Ui, top: f32, right: f32, bottom: f32, left: f32) -> Div {
    card(ui).pt(px(top)).pr(px(right)).pb(px(bottom)).pl(px(left))
}

pub fn card_head(ui: &Ui, title: &str, right: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .mb(px(14.))
        .min_h(px(22.))
        .child(text_w(
            ui,
            ui.tx(title),
            13.0,
            ui.t.ink,
            FontWeight::SEMIBOLD,
        ))
        .child(right)
}

pub fn page_head(ui: &Ui, title: &str, sub: Option<String>, actions: impl IntoElement) -> Div {
    let mut head = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .mb(px(14.))
        .min_h(px(34.))
        .child(
            div()
                .flex()
                .flex_col()
                .child(text_w(
                    ui,
                    ui.tx(title),
                    21.0,
                    ui.t.ink,
                    FontWeight::SEMIBOLD,
                ))
                .when_some(sub, |d, s| {
                    d.child(
                        div()
                            .mt(px(3.))
                            .child(text(ui, s, 12.0, ui.t.ink3)),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(actions),
        );
    head = head;
    head
}

#[derive(Clone, Copy, PartialEq)]
pub enum BtnKind {
    Normal,
    Primary,
    Ghost,
    Danger,
    Small,
    SmallGhost,
    SmallDanger,
    Link,
}

pub fn btn_base(ui: &Ui, id: impl Into<ElementId>, kind: BtnKind) ->Stateful<Div> {
    let size = match kind {
        BtnKind::Small | BtnKind::SmallGhost | BtnKind::SmallDanger => 12.0,
        BtnKind::Link => 12.0,
        _ => 12.5,
    };
    let color = match kind {
        BtnKind::Primary => ui.t.paper,
        BtnKind::Ghost => ui.t.ink2,
        BtnKind::Danger | BtnKind::SmallDanger => ui.t.bad,
        BtnKind::Link => ui.t.ink2,
        _ => ui.t.ink,
    };
    let d = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .flex_none()
        .font(theme::sans(FontWeight::MEDIUM))
        .text_size(px(size))
        .line_height(px(size * 1.5))
        .text_color(color)
        .cursor_pointer();
    match kind {
        BtnKind::Normal | BtnKind::Danger => d
            .h(px(32.))
            .px(px(12.))
            .rounded(px(8.))
            .bg(ui.t.card)
            .border_1()
            .border_color(if kind == BtnKind::Danger {
                ui.t.line_soft
            } else {
                ui.t.line
            })
            .hover(|s| s.bg(ui.t.raised)),
        BtnKind::Primary => d
            .h(px(32.))
            .px(px(12.))
            .rounded(px(8.))
            .bg(ui.t.ink)
            .border_1()
            .border_color(ui.t.ink)
            .hover(|s| s.opacity(0.9)),
        BtnKind::Ghost => d
            .h(px(32.))
            .px(px(12.))
            .rounded(px(8.))
            .bg(ui.t.card)
            .border_1()
            .border_color(ui.t.line_soft)
            .hover(|s| s.bg(ui.t.raised)),
        BtnKind::Small | BtnKind::SmallDanger => d
            .h(px(26.))
            .px(px(9.))
            .rounded(px(6.))
            .bg(ui.t.card)
            .border_1()
            .border_color(if kind == BtnKind::SmallDanger {
                ui.t.line_soft
            } else {
                ui.t.line
            })
            .hover(|s| s.bg(ui.t.raised)),
        BtnKind::SmallGhost => d
            .h(px(26.))
            .px(px(9.))
            .rounded(px(6.))
            .bg(ui.t.card)
            .border_1()
            .border_color(ui.t.line_soft)
            .hover(|s| s.bg(ui.t.raised)),
        BtnKind::Link => d
            .h(px(20.))
            .px(px(0.))
            .hover(|s| s.text_color(ui.t.accent_ink)),
    }
}

pub fn btn(
    ui: &Ui,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: BtnKind,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) ->Stateful<Div> {
    btn_base(ui, id, kind)
        .child(label.into())
        .on_click(on_click)
}

pub fn btn_rich(
    ui: &Ui,
    id: impl Into<ElementId>,
    kind: BtnKind,
    child: impl IntoElement,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) ->Stateful<Div> {
    btn_base(ui, id, kind).child(child).on_click(on_click)
}

pub fn btn_icon(
    ui: &Ui,
    id: impl Into<ElementId>,
    icon: I,
    size: f32,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) ->Stateful<Div> {
    div()
        .id(id)
        .w(px(26.))
        .h(px(26.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|s| s.bg(ui.t.raised))
        .child(super::icons::icon(icon, size, ui.t.ink3))
        .on_click(on_click)
}

pub fn chip(
    ui: &Ui,
    id: impl Into<ElementId>,
    label: &str,
    on: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) ->Stateful<Div> {
    let mut d = div()
        .id(id)
        .h(px(26.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .cursor_pointer()
        .font(theme::sans(FontWeight::NORMAL))
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(if on { ui.t.ink } else { ui.t.ink2 })
        .border_1()
        .border_color(if on { ui.t.line } else { ui.t.card })
        .bg(if on { ui.t.raised } else { ui.t.card })
        .hover(|s| s.bg(ui.t.raised))
        .child(ui.tx(label))
        .on_click(on_click);
    d = d;
    d
}

pub fn segment(
    ui: &Ui,
    id: impl Into<ElementId>,
    items: Vec<(String, bool)>,
    on_pick: impl Fn(usize, &ClickEvent, &mut Window, &mut App) + 'static,
) ->Stateful<Div> {
    let on_pick = std::rc::Rc::new(on_pick);
    let mut outer = div()
        .id(id)
        .flex()
        .items_center()
        .p(px(2.))
        .rounded(px(8.))
        .bg(ui.t.raised)
        .border_1()
        .border_color(ui.t.line_soft);
    for (ix, (label, on)) in items.into_iter().enumerate() {
        let mut b = div()
            .id(ElementId::named_usize("seg", ix))
            .h(px(24.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .cursor_pointer()
            .font(theme::sans(FontWeight::NORMAL))
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(if on { ui.t.ink } else { ui.t.ink2 })
            .child(label)
            .on_click({
                let on_pick = on_pick.clone();
                move |ev, window, cx| on_pick(ix, ev, window, cx)
            });
        if on {
            b = b
                .bg(ui.t.card)
                .border_1()
                .border_color(ui.t.line);
        }
        outer = outer.child(b);
    }
    outer
}

pub fn switch(
    ui: &Ui,
    id: impl Into<ElementId>,
    on: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) ->Stateful<Div> {
    div()
        .id(id)
        .w(px(36.))
        .h(px(20.))
        .flex_none()
        .relative()
        .rounded(px(10.))
        .border_1()
        .border_color(if on { ui.t.accent } else { ui.t.line })
        .bg(if on { ui.t.accent } else { ui.t.raised })
        .cursor_pointer()
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(if on { 18. } else { 2. }))
                .w(px(14.))
                .h(px(14.))
                .rounded(px(7.))
                .bg(if on { gpui::white() } else { ui.t.ink3 }),
        )
        .on_click(on_click)
}

pub fn tag(ui: &Ui, label: &str, on: bool) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(18.))
        .px(px(6.))
        .rounded(px(5.))
        .border_1()
        .border_color(if on { ui.t.accent.opacity(0.35) } else { ui.t.line })
        .bg(if on { ui.t.accent_soft } else { ui.t.paper })
        .font(theme::sans(FontWeight::NORMAL))
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(if on { ui.t.accent_ink } else { ui.t.ink2 })
        .child(ui.tx(label))
}

/// 与原生 select 外观一致的取值框；点击循环切换选项。
pub fn select_box(
    ui: &Ui,
    id: impl Into<ElementId>,
    value: &str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) ->Stateful<Div> {
    div()
        .id(id)
        .h(px(32.))
        .pl(px(10.))
        .pr(px(8.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(8.))
        .bg(ui.t.raised)
        .border_1()
        .border_color(ui.t.line)
        .cursor_pointer()
        .hover(|s| s.border_color(ui.t.accent))
        .child(
            div()
                .font(theme::sans(FontWeight::NORMAL))
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(ui.t.ink)
                .child(value.to_string()),
        )
        .child(super::icons::icon(I::Down, 12.0, ui.t.ink3))
        .on_click(on_click)
}

pub fn field(
    ui: &Ui,
    input: Entity<TextInput>,
    width: f32,
    height: f32,
) -> Div {
    div()
        .w(px(width))
        .h(px(height))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .bg(ui.t.raised)
        .border_1()
        .border_color(ui.t.line)
        .child(div().flex_1().h_full().child(input))
}

pub fn area(ui: &Ui, input: Entity<TextInput>, height: f32) -> Div {
    div()
        .w_full()
        .h(px(height))
        .p(px(12.))
        .rounded(px(8.))
        .bg(ui.t.raised)
        .border_1()
        .border_color(ui.t.line)
        .child(div().w_full().h_full().child(input))
}

pub fn input_style(ui: &Ui, multiline: bool, size: f32) -> InputStyle {
    InputStyle {
        font: theme::sans(FontWeight::NORMAL),
        font_size: px(size),
        line_height: theme::lh(size, 1.55),
        color: ui.t.ink,
        placeholder: ui.t.ink3,
        cursor: ui.t.accent_ink,
        selection: ui.t.accent_soft,
        multiline,
    }
}

pub fn meta(ui: &Ui, s: impl Into<SharedString>) -> Div {
    mono(ui, s, 11.0, ui.t.ink3)
}

pub fn toast(ui: &Ui, msg: &str) -> Div {
    div()
        .absolute()
        .left(px(0.))
        .right(px(0.))
        .bottom(px(34.))
        .flex()
        .justify_center()
        .child(
            div()
                .h(px(34.))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(8.))
                .bg(ui.t.ink)
                .text_color(ui.t.paper)
                .font(theme::sans(FontWeight::NORMAL))
                .text_size(px(12.5))
                .line_height(px(18.))
                .child(super::icons::icon(I::Check, 14.0, ui.t.paper))
                .child(msg.to_string()),
        )
}

pub fn divider(ui: &Ui) -> Div {
    div().h(px(1.)).w_full().bg(ui.t.line_soft)
}

pub fn kv_row(ui: &Ui, k: &str, v: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .h(px(34.))
        .border_b(px(1.))
        .border_color(ui.t.line_soft)
        .child(text(ui, ui.tx(k), 12.5, ui.t.ink2))
        .child(mono(ui, v, 11.5, ui.t.ink3))
}

pub fn icon_el(icon: I, size: f32, color: Hsla) -> AnyElement {
    super::icons::icon(icon, size, color).into_any_element()
}
