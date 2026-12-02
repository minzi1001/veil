use super::model::number_rects;
use super::*;
use crate::geometry::Rect;
use crate::i18n::Key;
use crate::input::{Key as InputKey, Mods};
use crate::theme::{Config, Theme, ThemeMode};
use crate::view::{modal::Text, Frame};

#[derive(Default)]
struct Labels(Vec<String>);
impl Text for Labels {
    fn width(&mut self, s: &str) -> f32 {
        s.chars().count() as f32 * 8.0
    }
    fn draw(&mut self, _: &mut Frame, s: &str, _: [u8; 3], _: i32, _: i32) {
        self.0.push(s.into());
    }
}

fn fixture() -> (SettingsForm, SettingsState, SettingsLayout) {
    let form = SettingsForm::from_config(&Config::default());
    let state = SettingsState::new(&form);
    let layout = layout(
        Rect {
            x: 0.0,
            y: 0.0,
            w: 1280.0,
            h: 1200.0,
        },
        1.0,
        &form,
        &mut Labels::default(),
        &buttons(),
        0,
    );
    (form, state, layout)
}
fn index(form: &SettingsForm, key: Key) -> usize {
    form.fields.iter().position(|f| f.label == key).unwrap()
}
fn click(state: &mut SettingsState, form: &mut SettingsForm, layout: &SettingsLayout, r: Rect) {
    state.on_click((r.x + r.w / 2.0, r.y + r.h / 2.0), layout, form);
}
fn key(state: &mut SettingsState, form: &mut SettingsForm, layout: &SettingsLayout, key: InputKey) {
    state.on_key(&key, Mods::default(), form, layout);
}

#[test]
fn settings_controls_number_click_typing_and_both_step_buttons() {
    let (mut form, mut state, layout) = fixture();
    let i = index(&form, Key::SettingsDocFontSize);
    let original = form.fields[i].value.clone();
    let [entry, minus, plus] = number_rects(layout.fields[i].control);
    click(&mut state, &mut form, &layout, entry);
    assert_eq!(
        form.fields[i].value, original,
        "点击数字框只编辑，不增加数值"
    );
    key(&mut state, &mut form, &layout, InputKey::Text("18".into()));
    key(&mut state, &mut form, &layout, InputKey::Enter);
    assert_eq!(form.fields[i].value, FieldValue::Number(18.0));
    click(&mut state, &mut form, &layout, minus);
    assert_eq!(form.fields[i].value, FieldValue::Number(17.0));
    click(&mut state, &mut form, &layout, plus);
    assert_eq!(form.fields[i].value, FieldValue::Number(18.0));
    key(&mut state, &mut form, &layout, InputKey::Down);
    assert_eq!(form.fields[i].value, FieldValue::Number(17.0));
    key(&mut state, &mut form, &layout, InputKey::Up);
    assert_eq!(form.fields[i].value, FieldValue::Number(18.0));
    key(&mut state, &mut form, &layout, InputKey::Text("999".into()));
    click(&mut state, &mut form, &layout, plus);
    assert_eq!(
        form.fields[i].value,
        FieldValue::Number(32.0),
        "到上限不循环回最小值"
    );
}

#[test]
fn settings_controls_number_cursor_validation_and_cancel() {
    let (mut form, mut state, layout) = fixture();
    let i = index(&form, Key::SettingsExportMarginMm);
    state.focused_field = i;
    form.begin_number(i);
    key(
        &mut state,
        &mut form,
        &layout,
        InputKey::Text("12.5".into()),
    );
    key(&mut state, &mut form, &layout, InputKey::Home);
    key(&mut state, &mut form, &layout, InputKey::Delete);
    assert_eq!(form.number_edit.as_ref().unwrap().text, "2.5");
    state.on_key(
        &InputKey::A,
        Mods {
            ctrl: true,
            ..Mods::default()
        },
        &mut form,
        &layout,
    );
    key(
        &mut state,
        &mut form,
        &layout,
        InputKey::Text("18.5".into()),
    );
    for invalid in ["中文", "NaN", "1e9", ".", "9999999999999999999999"] {
        key(
            &mut state,
            &mut form,
            &layout,
            InputKey::Text(invalid.into()),
        );
        assert_eq!(form.number_edit.as_ref().unwrap().text, "18.5");
    }
    key(&mut state, &mut form, &layout, InputKey::Enter);
    assert_eq!(form.fields[i].value, FieldValue::Number(18.5));
    form.begin_number(i);
    key(&mut state, &mut form, &layout, InputKey::Text("24".into()));
    key(&mut state, &mut form, &layout, InputKey::Escape);
    assert_eq!(
        form.fields[i].value,
        FieldValue::Number(18.5),
        "Esc 撤销输入缓冲"
    );
    form.begin_number(i);
    key(&mut state, &mut form, &layout, InputKey::Backspace);
    key(&mut state, &mut form, &layout, InputKey::Tab);
    assert_eq!(
        form.fields[i].value,
        FieldValue::Number(18.5),
        "空串离开时恢复原值"
    );
}

#[test]
fn settings_controls_font_size_updates_line_height_limits() {
    let (mut form, mut state, layout) = fixture();
    let size = index(&form, Key::SettingsDocFontSize);
    let line = index(&form, Key::SettingsDocLineHeight);
    state.focused_field = size;
    form.begin_number(size);
    key(&mut state, &mut form, &layout, InputKey::Text("30".into()));
    key(&mut state, &mut form, &layout, InputKey::Tab);
    assert_eq!(state.focused_field, line);
    assert_eq!(form.fields[line].value, FieldValue::Number(30.0));
    key(&mut state, &mut form, &layout, InputKey::Text("999".into()));
    key(&mut state, &mut form, &layout, InputKey::Enter);
    assert_eq!(form.apply(&Config::default()).doc_line_height, 90.0);
}

#[test]
fn settings_controls_dropdowns_choose_exact_values_and_escape_cancels() {
    let (mut form, mut state, layout) = fixture();
    for label in [
        Key::SettingsThemeMode,
        Key::SettingsUiLanguage,
        Key::SettingsDocMargin,
        Key::SettingsTabWidth,
    ] {
        let i = index(&form, label);
        let previous = form.fields[i].value.clone();
        let options = form.fields[i].choices();
        click(&mut state, &mut form, &layout, layout.fields[i].control);
        assert_eq!(form.fields[i].value, previous, "打开列表不改变值");
        key(&mut state, &mut form, &layout, InputKey::End);
        key(&mut state, &mut form, &layout, InputKey::Escape);
        assert_eq!(form.fields[i].value, previous);
        click(&mut state, &mut form, &layout, layout.fields[i].control);
        key(&mut state, &mut form, &layout, InputKey::End);
        key(&mut state, &mut form, &layout, InputKey::Enter);
        assert_eq!(form.fields[i].value, options.last().unwrap().clone());
        click(&mut state, &mut form, &layout, layout.fields[i].control);
        let g = choice_picker_geom(&layout, &form).unwrap();
        assert!(
            state.on_hover((g.rect.x + 1.0, g.rect.y + 1.0), &layout, &mut form)
                || form.choice_picker.as_ref().unwrap().sel == 0
        );
        assert_eq!(
            form.fields[i].value,
            options.last().unwrap().clone(),
            "悬停不提交新值"
        );
        click(
            &mut state,
            &mut form,
            &layout,
            Rect {
                h: g.row_h,
                ..g.rect
            },
        );
        assert_eq!(form.fields[i].value, options[0]);
    }
}

#[test]
fn settings_controls_small_window_popup_stays_inside_card_and_dismisses() {
    let (mut form, mut state, _) = fixture();
    let i = index(&form, Key::SettingsDocMargin);
    for scale in [1.0, 1.5, 2.0] {
        let layout = layout(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 640.0,
                h: 480.0,
            },
            scale,
            &form,
            &mut Labels::default(),
            &buttons(),
            i,
        );
        click(&mut state, &mut form, &layout, layout.fields[i].control);
        let g = choice_picker_geom(&layout, &form).unwrap();
        assert!(g.rect.y >= layout.card.y);
        assert!(g.rect.y + g.rect.h <= layout.card.y + layout.card.h);
        key(&mut state, &mut form, &layout, InputKey::End);
        let picker = form.choice_picker.as_ref().unwrap();
        assert!(picker.sel >= picker.top && picker.sel < picker.top + g.rows);
        click(&mut state, &mut form, &layout, layout.buttons[0]);
        assert!(
            form.choice_picker.is_none(),
            "点列表外只关闭列表，不误点后方按钮"
        );
    }
}

#[test]
fn settings_controls_paints_input_buffer_and_control_affordances() {
    let (mut form, mut state, layout) = fixture();
    state.focused_field = index(&form, Key::SettingsDocFontSize);
    form.begin_number(state.focused_field);
    key(&mut state, &mut form, &layout, InputKey::Text("19".into()));
    let mut labels = Labels::default();
    let mut frame = Frame::new(1280, 1200, [255; 4]);
    let margin = index(&form, Key::SettingsExportMarginMm);
    form.fields[margin].value = FieldValue::Number(18.55);
    paint(
        &mut frame,
        layout.card,
        1.0,
        &Theme::of(ThemeMode::Light, false),
        &form,
        &state,
        &layout,
        &buttons(),
        &mut labels,
    );
    for expected in ["19", "18.55", "−", "+", "▾"] {
        assert!(
            labels.0.iter().any(|s| s == expected),
            "缺少控件标识 {expected}"
        );
    }
    let toggle = index(&form, Key::SettingsAllowRemoteImages);
    click(
        &mut state,
        &mut form,
        &layout,
        layout.fields[toggle].control,
    );
    assert_eq!(form.fields[toggle].value, FieldValue::Toggle(true));
    labels.0.clear();
    paint(
        &mut frame,
        layout.card,
        1.0,
        &Theme::of(ThemeMode::Light, false),
        &form,
        &state,
        &layout,
        &buttons(),
        &mut labels,
    );
    assert!(labels.0.iter().any(|s| s == "✓"));
    assert_eq!(
        form.apply(&Config::default()).doc_font_size,
        19.0,
        "切到其他控件先提交输入"
    );
}
