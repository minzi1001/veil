//! 设置模态交互：焦点/滚动状态、Tab 顺序、命中与键盘/点击处理。

use crate::geometry::Rect;
use crate::input::Key as InputKey;

use super::layout::{SettingsLayout, BUTTON_TAB_ORDER};
use super::model::{
    choice_picker_geom, font_picker_geom, number_rects, ChoicePicker, FieldKind, FieldValue,
    NumberEdit, SettingsForm, FONT_PICKER_MAX_ROWS,
};

impl NumberEdit {
    pub(crate) fn selection(&self) -> std::ops::Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }

    pub(crate) fn replace(&mut self, text: &str, integers_only: bool) {
        if !text
            .bytes()
            .all(|b| b.is_ascii_digit() || (!integers_only && b == b'.'))
        {
            return;
        }
        let range = self.selection();
        let mut next = self.text.clone();
        next.replace_range(range.clone(), text);
        if next.len() > 16 || next.bytes().filter(|b| *b == b'.').count() > 1 {
            return;
        }
        self.text = next;
        self.cursor = range.start + text.len();
        self.anchor = self.cursor;
    }
}

/// 设置模态交互状态：焦点字段（Tab 切）+ 悬停（按钮/控件）+ 清除按钮悬停。
#[derive(Clone, Copy, Debug)]
pub(crate) struct SettingsState {
    pub(crate) focused_field: usize,
    pub(crate) focused_button: Option<usize>,
    pub(crate) hovered_button: Option<usize>,
    pub(crate) hovered_clear: bool,
    /// 低高度/窄窗口下的字段滚动首行（DEF-T07-E1-001）。
    pub(crate) scroll_rows: usize,
}

impl SettingsState {
    pub(crate) fn new(form: &SettingsForm) -> Self {
        // 初始焦点落在第一个非只读字段上；没有则落在第一个按钮。
        let first_editable = form.fields.iter().position(|f| !f.read_only);
        Self {
            focused_field: first_editable.unwrap_or(0),
            focused_button: first_editable.is_none().then_some(BUTTON_TAB_ORDER[0]),
            hovered_button: None,
            hovered_clear: false,
            scroll_rows: 0,
        }
    }

    /// 滚轮/键盘滚动字段区：`delta` > 0 表示向上（朝首行）。
    /// 由 shell 在设置模态打开时调用，不触碰正文滚动。
    pub(crate) fn scroll(&mut self, delta: i32, max_scroll: usize) {
        let next = (self.scroll_rows as i32 + delta).clamp(0, max_scroll as i32);
        self.scroll_rows = next as usize;
    }

    /// 保证键盘焦点行落在可视区：焦点在窗口外时把可视区滚到包含它。
    pub(crate) fn reveal_focused(&mut self, scroll: usize, shown_rows: usize) {
        if self.focused_button.is_some() || shown_rows == 0 {
            return;
        }
        if self.focused_field < scroll {
            self.scroll_rows = self.focused_field;
        } else if self.focused_field >= scroll + shown_rows {
            self.scroll_rows = self.focused_field + 1 - shown_rows;
        }
    }

    /// Tab 顺序：非只读字段（按视觉行序）→ OK → Restore Defaults → Cancel；
    /// Shift+Tab 反向。线性不环形：首项再 Shift+Tab / 末项再 Tab 原地不动，
    /// 避免键盘用户在面板里「绕圈」丢失当前位置。
    pub(crate) fn tab(&mut self, form: &SettingsForm, shift: bool) {
        let non_readonly: Vec<usize> = form
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.read_only)
            .map(|(i, _)| i)
            .collect();
        let total = non_readonly.len() + BUTTON_TAB_ORDER.len();
        if total == 0 {
            return;
        }
        let cur_pos = match self.focused_button {
            Some(button) => {
                non_readonly.len()
                    + BUTTON_TAB_ORDER
                        .iter()
                        .position(|&index| index == button)
                        .unwrap_or(0)
            }
            None => non_readonly
                .iter()
                .position(|&i| i == self.focused_field)
                .unwrap_or(0),
        };
        let next = if shift {
            cur_pos.saturating_sub(1)
        } else {
            (cur_pos + 1).min(total - 1)
        };
        if next < non_readonly.len() {
            self.focused_field = non_readonly[next];
            self.focused_button = None;
        } else {
            self.focused_button = Some(BUTTON_TAB_ORDER[next - non_readonly.len()]);
        }
    }

    /// 字段值切换：toggle / radio / dropdown 点击或空格键触发。
    pub(crate) fn toggle_field(&mut self, form: &mut SettingsForm) {
        if self.focused_button.is_some() {
            return;
        }
        form.commit_number();
        let Some(field) = form.fields.get(self.focused_field) else {
            return;
        };
        if field.read_only {
            return;
        }
        let choices = field.choices();
        if !choices.is_empty() {
            let sel = choices
                .iter()
                .position(|value| *value == field.value)
                .unwrap_or(0);
            form.choice_picker = Some(ChoicePicker {
                field: self.focused_field,
                sel,
                top: 0,
            });
            return;
        }
        // 字体字段沿用可搜索的候选弹层。
        if matches!(
            form.fields.get(self.focused_field).map(|f| &f.kind),
            Some(FieldKind::FontFamily)
        ) {
            form.open_font_picker();
            return;
        }
        if matches!(form.fields[self.focused_field].kind, FieldKind::Number(_)) {
            form.begin_number(self.focused_field);
            return;
        }
        let Some(f) = form.fields.get_mut(self.focused_field) else {
            return;
        };
        if f.read_only {
            return;
        }
        match (&f.kind, &mut f.value) {
            (FieldKind::Toggle, FieldValue::Toggle(b)) => *b = !*b,
            _ => {}
        }
    }

    /// 数字输入框按键（用于数字输入的 +/- 调整）。
    pub(crate) fn adjust_number(&mut self, form: &mut SettingsForm, delta: f32) {
        if self.focused_button.is_some() {
            return;
        }
        form.commit_number();
        let Some(f) = form.fields.get_mut(self.focused_field) else {
            return;
        };
        if f.read_only {
            return;
        }
        let FieldKind::Number(range) = &f.kind else {
            return;
        };
        if let FieldValue::Number(v) = &mut f.value {
            *v = (*v + delta * range.step).clamp(range.min, range.max);
            if range.integers_only {
                *v = *v as i32 as f32;
            }
            // tab_width 只允许 2 或 4
            if range.min == 2.0 && range.max == 4.0 && range.integers_only {
                let n = *v as u8;
                *v = if n == 2 || n == 4 { n as f32 } else { 4.0 };
            }
        }
        form.sync_line_height();
    }

    /// 候选项悬停只更新高亮，不提交值。
    pub(crate) fn on_hover(
        &mut self,
        mouse: (f32, f32),
        layout: &SettingsLayout,
        form: &mut SettingsForm,
    ) -> bool {
        let g = choice_picker_geom(layout, form).or_else(|| font_picker_geom(layout, form));
        let Some(g) = g.filter(|g| hit(mouse, &g.rect)) else {
            return false;
        };
        let row = ((mouse.1 - g.rect.y) / g.row_h).floor() as usize;
        let (top, sel) = if let Some(picker) = form.choice_picker.as_mut() {
            (picker.top, &mut picker.sel)
        } else if let Some(picker) = form.font_picker.as_mut().filter(|p| !p.hits.is_empty()) {
            (picker.top, &mut picker.sel)
        } else {
            return false;
        };
        let next = top + row.min(g.rows - 1);
        let changed = *sel != next;
        *sel = next;
        changed
    }

    /// 点击处理：返回被激活的按钮 id，或 None（切换了字段但没点击按钮）。
    pub(crate) fn on_click(
        &mut self,
        mouse: (f32, f32),
        layout: &SettingsLayout,
        form: &mut SettingsForm,
    ) -> Option<u16> {
        if form.choice_picker.is_some() {
            if let Some(g) = choice_picker_geom(layout, form) {
                if hit(mouse, &g.rect) {
                    let row = ((mouse.1 - g.rect.y) / g.row_h).floor() as usize;
                    if let Some(picker) = form.choice_picker.as_mut() {
                        picker.sel = picker.top + row.min(g.rows - 1);
                    }
                    form.apply_choice();
                    return None;
                }
            }
            form.choice_picker = None;
            return None;
        }
        // 字体弹层优先：点候选即选中关闭；点其它位置则先关闭弹层再按常规路由。
        if form.font_picker.is_some() {
            if let Some(g) = font_picker_geom(layout, form) {
                if hit(mouse, &g.rect) {
                    let row = ((mouse.1 - g.rect.y) / g.row_h).floor().max(0.0) as usize;
                    let row = row.min(g.rows.saturating_sub(1));
                    let top = form.font_picker.as_ref().map_or(0, |p| p.top);
                    form.pick_font_hit(top + row);
                    return None;
                }
            }
            form.close_font_picker();
        }
        form.commit_number();
        // 先检按钮
        for (i, r) in layout.buttons.iter().enumerate() {
            if hit(mouse, r) {
                return layout.button_ids.get(i).copied();
            }
        }
        // 清除窗口几何
        if let Some(r) = layout.window_geom_clear {
            if hit(mouse, &r) {
                if let Some(f) = form
                    .fields
                    .iter_mut()
                    .find(|f| matches!(f.kind, FieldKind::WindowGeom))
                {
                    f.value = FieldValue::Geom(None);
                }
                return None;
            }
        }
        // 检字段矩形（切换焦点 + 触发值变更）
        for (i, r) in layout.fields.iter().enumerate() {
            if hit(mouse, &r.control) || hit(mouse, &r.label) {
                if !form.fields.get(i).map_or(true, |f| f.read_only) {
                    self.focused_field = i;
                    self.focused_button = None;
                    let number = matches!(form.fields[i].kind, FieldKind::Number(_))
                        && form.fields[i].choices().is_empty();
                    if number {
                        let [_, minus, plus] = number_rects(r.control);
                        if hit(mouse, &minus) {
                            self.adjust_number(form, -1.0);
                        }
                        if hit(mouse, &plus) {
                            self.adjust_number(form, 1.0);
                        }
                        form.begin_number(i);
                    } else if hit(mouse, &r.control) {
                        self.toggle_field(form);
                        if let Some(g) = choice_picker_geom(layout, form) {
                            form.move_choice(0, g.rows);
                        }
                    }
                }
                return None;
            }
        }
        None
    }

    /// 键盘处理：弹层和数字编辑优先；激活表单按钮时返回按钮 id。
    pub(crate) fn on_key(
        &mut self,
        key: &InputKey,
        mods: crate::input::Mods,
        form: &mut SettingsForm,
        layout: &SettingsLayout,
    ) -> Option<u16> {
        let shift = mods.shift;
        if form.choice_picker.is_some() {
            let rows = choice_picker_geom(layout, form).map_or(1, |g| g.rows);
            match key {
                InputKey::Escape => form.choice_picker = None,
                InputKey::Up => form.move_choice(-1, rows),
                InputKey::Down => form.move_choice(1, rows),
                InputKey::Home => form.move_choice(-100, rows),
                InputKey::End => form.move_choice(100, rows),
                InputKey::Enter => form.apply_choice(),
                InputKey::Text(t) if t == " " => form.apply_choice(),
                InputKey::Tab => {
                    form.choice_picker = None;
                    self.tab(form, shift);
                }
                _ => {}
            }
            return None;
        }
        // 字体弹层打开时独占键盘：输入即筛选，↑↓ 选择，Enter 确认，Esc 取消。
        if form.font_picker.is_some() {
            match key {
                InputKey::Escape => form.close_font_picker(),
                InputKey::Up => form.font_picker_move(-1),
                InputKey::Down => form.font_picker_move(1),
                InputKey::PageUp => form.font_picker_move(-(FONT_PICKER_MAX_ROWS as i32)),
                InputKey::PageDown => form.font_picker_move(FONT_PICKER_MAX_ROWS as i32),
                InputKey::Enter => form.apply_font_picker(),
                InputKey::Backspace => form.font_query_pop(),
                InputKey::Text(t) => form.font_query_push(t),
                _ => {}
            }
            return None;
        }
        if self.focused_button.is_none()
            && form.number_edit.is_none()
            && matches!(
                key,
                InputKey::Text(_)
                    | InputKey::Backspace
                    | InputKey::Delete
                    | InputKey::Left
                    | InputKey::Right
                    | InputKey::Home
                    | InputKey::End
                    | InputKey::A
            )
        {
            form.begin_number(self.focused_field);
        }
        if form.number_edit.is_some() {
            match key {
                InputKey::Tab => form.commit_number(),
                InputKey::Enter => {
                    form.commit_number();
                    return None;
                }
                InputKey::Escape => {
                    form.number_edit = None;
                    return None;
                }
                InputKey::Up | InputKey::Down => {
                    self.adjust_number(form, if *key == InputKey::Up { 1.0 } else { -1.0 });
                    form.begin_number(self.focused_field);
                    return None;
                }
                _ => {
                    let edit = form.number_edit.as_mut().unwrap();
                    let integers_only = matches!(form.fields[edit.field].kind, FieldKind::Number(range) if range.integers_only);
                    match key {
                        InputKey::A if mods.ctrl && !mods.alt => {
                            edit.anchor = 0;
                            edit.cursor = edit.text.len();
                        }
                        InputKey::Left | InputKey::Right | InputKey::Home | InputKey::End => {
                            edit.cursor = match key {
                                InputKey::Home => 0,
                                InputKey::End => edit.text.len(),
                                InputKey::Left if !shift && edit.cursor != edit.anchor => {
                                    edit.selection().start
                                }
                                InputKey::Right if !shift && edit.cursor != edit.anchor => {
                                    edit.selection().end
                                }
                                InputKey::Left => edit.cursor.saturating_sub(1),
                                _ => (edit.cursor + 1).min(edit.text.len()),
                            };
                            if !shift {
                                edit.anchor = edit.cursor;
                            }
                        }
                        InputKey::Backspace | InputKey::Delete => {
                            if edit.cursor == edit.anchor {
                                if *key == InputKey::Backspace {
                                    edit.anchor = edit.cursor.saturating_sub(1);
                                } else {
                                    edit.anchor = (edit.cursor + 1).min(edit.text.len());
                                }
                            }
                            edit.replace("", integers_only);
                        }
                        InputKey::Text(t) if !mods.ctrl || mods.alt => {
                            edit.replace(t, integers_only)
                        }
                        _ => {}
                    }
                    return None;
                }
            }
        }
        let result = match key {
            InputKey::Escape => {
                // 返回最后一个按钮 id（通常是 Cancel）
                layout.button_ids.last().copied()
            }
            InputKey::Enter => {
                // 字段上 Enter 与 Space 等价：打开字体弹层 / 切换主题、语言、开关。
                // 只有焦点落在按钮上时才作为「按下按钮」返回 id。
                match self.focused_button {
                    Some(i) => layout.button_ids.get(i).copied(),
                    None => {
                        self.toggle_field(form);
                        None
                    }
                }
            }
            InputKey::Tab => {
                self.tab(form, shift);
                if self.focused_button.is_none() {
                    form.begin_number(self.focused_field);
                }
                None
            }
            InputKey::Up => {
                self.adjust_number(form, 1.0);
                None
            }
            InputKey::Down => {
                self.adjust_number(form, -1.0);
                None
            }
            InputKey::Left
                if form
                    .fields
                    .get(self.focused_field)
                    .map_or(false, |f| matches!(f.kind, FieldKind::FontFamily)) =>
            {
                form.cycle_font(-1);
                None
            }
            InputKey::Right
                if form
                    .fields
                    .get(self.focused_field)
                    .map_or(false, |f| matches!(f.kind, FieldKind::FontFamily)) =>
            {
                form.cycle_font(1);
                None
            }
            InputKey::Left
                if form
                    .fields
                    .get(self.focused_field)
                    .map_or(false, |f| matches!(f.kind, FieldKind::Number(_))) =>
            {
                self.adjust_number(form, -1.0);
                None
            }
            InputKey::Right
                if form
                    .fields
                    .get(self.focused_field)
                    .map_or(false, |f| matches!(f.kind, FieldKind::Number(_))) =>
            {
                self.adjust_number(form, 1.0);
                None
            }
            InputKey::Text(t) if t == " " => {
                if let Some(i) = self.focused_button {
                    layout.button_ids.get(i).copied()
                } else {
                    self.toggle_field(form);
                    None
                }
            }
            _ => None,
        };
        if let Some(g) = choice_picker_geom(layout, form) {
            form.move_choice(0, g.rows);
        }
        result
    }
}

fn hit(mouse: (f32, f32), r: &Rect) -> bool {
    let (x, y) = mouse;
    r.w > 0.0 && r.h > 0.0 && x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
}
