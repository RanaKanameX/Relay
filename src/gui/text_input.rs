//! 自绘文本输入：单行与多行（用于设置项与「文字」页），基于 GPUI 的 IME 接口。

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    actions, fill, point, px, size, App, Bounds, ClipboardItem, ContentMask, Context, CursorStyle,
    Element, ElementId, ElementInputHandler, EntityInputHandler, FocusHandle, Focusable,
    Font, GlobalElementId, Hsla, InspectorElementId, KeyDownEvent, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Render, ShapedLine,
    SharedString, Style, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window,
    WrappedLine,
};
use unicode_segmentation::UnicodeSegmentation;

actions!(
    relay_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
    ]
);

#[derive(Clone)]
pub struct InputStyle {
    pub font: Font,
    pub font_size: Pixels,
    pub line_height: Pixels,
    pub color: Hsla,
    pub placeholder: Hsla,
    pub cursor: Hsla,
    pub selection: Hsla,
    pub multiline: bool,
}

enum LastLayout {
    None,
    Single(ShapedLine),
    Multi(Vec<WrappedLine>, Vec<usize>),
}

pub struct TextInput {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_bounds: Option<Bounds<Pixels>>,
    scroll_x: Pixels,
    layout: LastLayout,
    is_selecting: bool,
    style: InputStyle,
    dirty: bool,
    submit_tx: Option<async_channel::Sender<()>>,
}

struct PrepaintState {
    layout: LastLayout,
    scroll_x: Pixels,
    ellipsis: Option<(ShapedLine, Pixels)>,
    cursor: Option<PaintQuad>,
    selection: Vec<PaintQuad>,
}

impl TextInput {
    pub fn new(
        style: InputStyle,
        placeholder: impl Into<SharedString>,
        submit_tx: Option<async_channel::Sender<()>>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: SharedString::default(),
            placeholder: placeholder.into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_bounds: None,
            scroll_x: px(0.),
            layout: LastLayout::None,
            is_selecting: false,
            style,
            dirty: false,
            submit_tx,
        }
    }

    pub fn content(&self) -> &str {
        &self.content
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn clear_dirty(&mut self) {
        self.dirty = false;
    }

    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.content.as_ref() == text {
            return;
        }
        self.content = text.to_string().into();
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.dirty = false;
        cx.notify();
    }

    pub fn set_style(&mut self, style: InputStyle, cx: &mut Context<Self>) {
        self.style = style;
        cx.notify();
    }

    pub fn set_placeholder(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.placeholder = text.into();
        cx.notify();
    }

    fn emit_submit(&self) {
        if let Some(tx) = self.submit_tx.as_ref() {
            let _ = tx.try_send(());
        }
    }

    fn insert(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, text, window, cx);
    }

    fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        if key == "enter" {
            if self.style.multiline && !event.keystroke.modifiers.control {
                self.insert("\n", window, cx);
            } else {
                self.emit_submit();
            }
        } else if key == "escape" {
            window.blur(cx);
        }
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx)
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx)
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx)
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let prev = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == prev {
                return;
            }
            self.select_to(prev, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next {
                return;
            }
            self.select_to(next, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let text = if self.style.multiline {
                text
            } else {
                text.replace(['\n', '\r'], " ")
            };
            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_selecting = true;
        window.focus(&self.focus_handle, cx);
        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), window, cx)
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    /// 多行：y 决定逻辑行，x 决定行内偏移。
    fn index_for_mouse_position(&self, position: gpui::Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }
        let Some(bounds) = self.last_bounds.as_ref() else {
            return 0;
        };
        let x = position.x - bounds.left();
        let y = position.y - bounds.top();
        match &self.layout {
            LastLayout::Single(line) => {
                if y < px(0.) {
                    0
                } else if y > bounds.size.height {
                    self.content.len()
                } else {
                    line.closest_index_for_x(x + self.scroll_x)
                }
            }
            LastLayout::Multi(lines, starts) if !lines.is_empty() => {
                let lh = self.style.line_height;
                let mut top = px(0.);
                for (ix, line) in lines.iter().enumerate() {
                    let rows = line.wrap_boundaries().len() + 1;
                    let h = lh * rows as f32;
                    if y < top + h || ix == lines.len() - 1 {
                        let local_y = (y - top).clamp(px(0.), h - px(1.));
                        let local = line
                            .closest_index_for_position(point(x, local_y), lh)
                            .unwrap_or_else(|ix| ix);
                        return (starts[ix] + local).min(self.content.len());
                    }
                    top += h;
                }
                self.content.len()
            }
            _ => 0,
        }
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }

    /// 逻辑行起点（'\n' 之后的位置）。
    fn line_starts(&self) -> Vec<usize> {
        let mut starts = vec![0];
        for (idx, ch) in self.content.char_indices() {
            if ch == '\n' {
                starts.push(idx + 1);
            }
        }
        starts
    }

    /// 光标在一行内的相对位置。返回 (行序号, x, y)。
    fn cursor_spot(&self) -> Option<(usize, Pixels, Pixels)> {
        match &self.layout {
            LastLayout::Single(line) => {
                Some((0, line.x_for_index(self.cursor_offset()), px(0.)))
            }
            LastLayout::Multi(lines, starts) => {
                let cursor = self.cursor_offset();
                let mut ix = 0;
                for (i, start) in starts.iter().enumerate() {
                    let end = starts
                        .get(i + 1)
                        .map(|s| s - 1)
                        .unwrap_or(self.content.len());
                    if cursor >= *start && cursor <= end {
                        ix = i;
                        break;
                    }
                    ix = i;
                }
                let start = *starts.get(ix)?;
                let line = lines.get(ix)?;
                let local = cursor.saturating_sub(start);
                let p = line.position_for_index(local, self.style.line_height)?;
                let mut y = px(0.);
                for l in lines.iter().take(ix) {
                    y += self.style.line_height * (l.wrap_boundaries().len() + 1) as f32;
                }
                Some((ix, p.x, y + p.y))
            }
            LastLayout::None => None,
        }
    }

    fn selection_quads(
        &self,
        bounds: &Bounds<Pixels>,
        lines: &[WrappedLine],
        starts: &[usize],
    ) -> Vec<PaintQuad> {
        let mut out = Vec::new();
        let sel = self.selected_range.clone();
        if sel.is_empty() {
            return out;
        }
        let lh = self.style.line_height;
        let mut top = px(0.);
        for (ix, line) in lines.iter().enumerate() {
            let start = starts[ix];
            let end = starts.get(ix + 1).map(|s| s - 1).unwrap_or(self.content.len());
            let s = sel.start.max(start).min(end);
            let e = sel.end.max(start).min(end);
            if s < e {
                // 逐字符画，换行时自动分段。
                let mut idx = s;
                while idx < e {
                    let next = self.next_boundary(idx).min(e);
                    if let (Some(p0), Some(p1)) = (
                        line.position_for_index(idx - start, lh),
                        line.position_for_index(next - start, lh),
                    ) {
                        let (x0, x1) = (p0.x, p1.x);
                        let y = top + p0.y;
                        if x1 > x0 {
                            out.push(fill(
                                Bounds::new(
                                    point(bounds.left() + x0, bounds.top() + y),
                                    size(x1 - x0, lh),
                                ),
                                self.style.selection,
                            ));
                        } else {
                            out.push(fill(
                                Bounds::new(
                                    point(bounds.left() + x0, bounds.top() + y),
                                    size((bounds.size.width - x0).max(px(1.)), lh),
                                ),
                                self.style.selection,
                            ));
                        }
                    }
                    idx = next;
                }
            }
            top += lh * (line.wrap_boundaries().len() + 1) as f32;
        }
        out
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        self.dirty = true;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        let insertion_start_utf16 = self.offset_to_utf16(range.start);
        let inserted_length_utf16 = new_text.encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|selected| {
                self.range_from_utf16(
                    &(insertion_start_utf16 + selected.start.min(inserted_length_utf16)
                        ..insertion_start_utf16 + selected.end.min(inserted_length_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;
        self.dirty = true;

        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        let lh = self.style.line_height;
        match &self.layout {
            LastLayout::Single(line) => {
                let y = bounds.top() + ((bounds.size.height - lh) / 2.).max(px(0.));
                Some(Bounds::from_corners(
                    point(
                        bounds.left() - self.scroll_x + line.x_for_index(range.start),
                        y,
                    ),
                    point(
                        bounds.left() - self.scroll_x + line.x_for_index(range.end),
                        y + lh,
                    ),
                ))
            }
            LastLayout::Multi(lines, starts) => {
                let mut ix = 0;
                for (i, start) in starts.iter().enumerate() {
                    if range.start >= *start {
                        ix = i;
                    }
                }
                let start = *starts.get(ix)?;
                let line = lines.get(ix)?;
                let p0 = line.position_for_index(range.start.saturating_sub(start), lh)?;
                let p1 = line.position_for_index(range.end.saturating_sub(start), lh)?;
                let mut y = px(0.);
                for l in lines.iter().take(ix) {
                    y += lh * (l.wrap_boundaries().len() + 1) as f32;
                }
                Some(Bounds::from_corners(
                    point(bounds.left() + p0.x, bounds.top() + y + p0.y),
                    point(bounds.left() + p1.x, bounds.top() + y + p1.y + lh),
                ))
            }
            LastLayout::None => None,
        }
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        position: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let local = self.last_bounds?.localize(&position)?;
        let x = local.x;
        let y = local.y;
        let lh = self.style.line_height;
        match &self.layout {
            LastLayout::Single(line) => {
                let i = line.closest_index_for_x(x + self.scroll_x);
                Some(self.offset_to_utf16(i))
            }
            LastLayout::Multi(lines, starts) => {
                let mut top = px(0.);
                for (ix, line) in lines.iter().enumerate() {
                    let h = lh * (line.wrap_boundaries().len() + 1) as f32;
                    if y < top + h || ix == lines.len() - 1 {
                        let i = line
                            .closest_index_for_position(point(x, y - top), lh)
                            .unwrap_or_else(|i| i);
                        return Some(self.offset_to_utf16(starts[ix] + i));
                    }
                    top += h;
                }
                Some(0)
            }
            LastLayout::None => None,
        }
    }
}

struct TextElement {
    input: gpui::Entity<TextInput>,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = gpui::relative(1.).into();
        style.size.height = gpui::relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let style = input.style.clone();

        let (display_text, text_color) = if content.is_empty() {
            (input.placeholder.clone(), style.placeholder)
        } else {
            (content.clone(), style.color)
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font.clone(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked_range) = input.marked_range.as_ref() {
            vec![
                TextRun {
                    len: marked_range.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked_range.end - marked_range.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked_range.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };

        let mut selection = Vec::new();
        let mut scroll_x = px(0.);
        let mut ellipsis = None;
        let (layout, cursor) = if style.multiline {
            let lines = window
                .text_system()
                .shape_text(
                    display_text.clone(),
                    style.font_size,
                    &runs,
                    Some(bounds.size.width),
                    None,
                )
                .unwrap_or_default();
            let starts = input.line_starts();
            let mut quads = Vec::new();
            if !selected_range.is_empty() {
                quads = input.selection_quads(&bounds, &lines, &starts);
            }
            let cursor_quad = if selected_range.is_empty() {
                input
                    .with_layout_multi(&lines, &starts)
                    .map(|(x, y)| {
                        fill(
                            Bounds::new(
                                point(bounds.left() + x, bounds.top() + y),
                                size(px(2.), style.line_height),
                            ),
                            style.cursor,
                        )
                    })
            } else {
                None
            };
            selection = quads;
            (
                LastLayout::Multi(lines.into_iter().collect(), starts),
                cursor_quad,
            )
        } else {
            let line = window
                .text_system()
                .shape_line(display_text.clone(), style.font_size, &runs, None);
            let text_y = bounds.top() + ((bounds.size.height - style.line_height) / 2.).max(px(0.));
            let line_width = line.width();
            let cursor_x = line.x_for_index(cursor);
            let focused = input.focus_handle.is_focused(window);
            let overflow = line_width > bounds.size.width;
            if focused && overflow {
                scroll_x = (cursor_x + px(3.) - bounds.size.width).max(px(0.));
            }
            if !focused && overflow && !display_text.is_empty() {
                // 未聚焦时超出宽度：按 CSS `text-overflow: ellipsis` 截断显示并在右侧画省略号。
                let ell_run = TextRun {
                    len: "…".len(),
                    font: style.font.clone(),
                    color: text_color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let ell_line = window
                    .text_system()
                    .shape_line("…".into(), style.font_size, &[ell_run], None);
                let clip_width = (bounds.size.width - ell_line.width()).max(px(0.));
                ellipsis = Some((ell_line, clip_width));
            }
            if !selected_range.is_empty() {
                let x0 = line.x_for_index(selected_range.start) - scroll_x;
                let x1 = line.x_for_index(selected_range.end) - scroll_x;
                selection.push(fill(
                    Bounds::new(
                        point(bounds.left() + x0, text_y),
                        size((x1 - x0).max(px(1.)), style.line_height),
                    ),
                    style.selection,
                ));
            }
            let quad = fill(
                Bounds::new(
                    point(bounds.left() + cursor_x - scroll_x, text_y),
                    size(px(2.), style.line_height),
                ),
                style.cursor,
            );
            (LastLayout::Single(line), Some(quad))
        };

        PrepaintState {
            layout,
            scroll_x,
            ellipsis,
            cursor,
            selection,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        let cursor_offset = self.input.read(cx).cursor_offset();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );

        let style = self.input.read(cx).style.clone();
        let lh = style.line_height;
        let mut cursor = prepaint.cursor.take();
        let scroll_x = prepaint.scroll_x;
        let ellipsis = prepaint.ellipsis.take();
        let text_y = bounds.top() + ((bounds.size.height - lh) / 2.).max(px(0.));

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for quad in prepaint.selection.drain(..) {
                window.paint_quad(quad);
            }

            match &prepaint.layout {
                LastLayout::Single(line) => {
                    let clip_width = ellipsis
                        .as_ref()
                        .map(|(_, width)| *width)
                        .unwrap_or(bounds.size.width);
                    let text_bounds = Bounds::new(
                        bounds.origin,
                        size(clip_width.max(px(0.)), bounds.size.height),
                    );
                    window.with_content_mask(Some(ContentMask { bounds: text_bounds }), |window| {
                        let _ = line.paint(
                            point(bounds.left() - scroll_x, text_y),
                            lh,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    });
                    if let Some((ell_line, clip_width)) = ellipsis.as_ref() {
                        let _ = ell_line.paint(
                            point(bounds.left() + *clip_width, text_y),
                            lh,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    }
                }
                LastLayout::Multi(lines, starts) => {
                    let mut top = px(0.);
                    for (ix, line) in lines.iter().enumerate() {
                        let _ = line.paint(
                            point(bounds.left(), bounds.top() + top),
                            lh,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                        if let Some(quad) = &mut cursor {
                            if let Some(c) = cursor_position_in_line(
                                line,
                                cursor_offset.saturating_sub(starts[ix]),
                                lh,
                            ) {
                                *quad = fill(
                                    Bounds::new(
                                        point(bounds.left() + c.x, bounds.top() + top + c.y),
                                        size(px(2.), lh),
                                    ),
                                    style.cursor,
                                );
                            }
                        }
                        top += lh * (line.wrap_boundaries().len() + 1) as f32;
                    }
                }
                LastLayout::None => {}
            }

            if focus_handle.is_focused(window) {
                if let Some(quad) = cursor {
                    window.paint_quad(quad);
                }
            }
        });

        let layout = std::mem::replace(&mut prepaint.layout, LastLayout::None);
        self.input.update(cx, |input, _cx| {
            input.layout = layout;
            input.last_bounds = Some(bounds);
            input.scroll_x = scroll_x;
        });
    }
}

impl TextInput {
    fn with_layout_multi(
        &self,
        lines: &[WrappedLine],
        starts: &[usize],
    ) -> Option<(Pixels, Pixels)> {
        let cursor = self.cursor_offset();
        let lh = self.style.line_height;
        let mut ix = 0;
        for (i, start) in starts.iter().enumerate() {
            let end = starts.get(i + 1).map(|s| s - 1).unwrap_or(self.content.len());
            if cursor >= *start && cursor <= end {
                ix = i;
                break;
            }
        }
        let line = lines.get(ix)?;
        let p = cursor_position_in_line(line, cursor.saturating_sub(starts[ix]), lh)?;
        let mut y = px(0.);
        for l in lines.iter().take(ix) {
            y += lh * (l.wrap_boundaries().len() + 1) as f32;
        }
        Some((p.x, y + p.y))
    }
}

fn cursor_position_in_line(
    line: &WrappedLine,
    local: usize,
    lh: Pixels,
) -> Option<gpui::Point<Pixels>> {
    line.position_for_index(local, lh)
}

impl Render for TextInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        gpui::div()
            .flex()
            .size_full()
            .key_context("RelayInput")
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_key_down(cx.listener(Self::on_key_down))
            .child(TextElement {
                input: cx.entity(),
            })
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
