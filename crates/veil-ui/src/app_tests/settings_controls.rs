use super::*;
use crate::view::settings::{BTN_CANCEL, BTN_OK, BTN_RESET_DEFAULTS};

fn edit_number(a: &mut App, key: crate::i18n::Key, value: &str) {
    let settings = a.ui_state.settings.as_mut().unwrap();
    let i = settings
        .form
        .fields
        .iter()
        .position(|f| f.label == key)
        .unwrap();
    settings.state.focused_field = i;
    settings.state.focused_button = None;
    settings.form.begin_number(i);
    a.route_key(crate::input::Key::Text(value.into()));
}

#[test]
fn settings_controls_save_cancel_reset_preserve_document_and_outline() {
    let config = MemConfig::default();
    *config.text.borrow_mut() = Some("outline_open = true\n".into());
    let text = config.text.clone();
    let saves = config.saves.clone();
    let mut a = app_theme(Box::new(config), Rc::new(Cell::new(Some(false))));
    let original = a.config.clone();
    let document = a.editor.session().serialize();
    a.open_settings();
    edit_number(&mut a, crate::i18n::Key::SettingsDocFontSize, "19");
    assert_eq!(a.config, original, "输入过程中不修改生效配置");
    a.resolve_settings(BTN_CANCEL);
    assert_eq!(a.config, original);
    assert!(saves.borrow().is_empty());
    a.open_settings();
    edit_number(&mut a, crate::i18n::Key::SettingsDocFontSize, "22");
    a.resolve_settings(BTN_OK);
    let parsed = theme::parse_config(text.borrow().as_ref().unwrap());
    assert_eq!(parsed.config.doc_font_size, 22.0);
    assert!(parsed.config.outline_open);
    a.open_settings();
    edit_number(&mut a, crate::i18n::Key::SettingsDocFontSize, "30");
    a.resolve_settings(BTN_RESET_DEFAULTS);
    a.resolve_settings(BTN_OK);
    assert_eq!(
        a.config.doc_font_size,
        theme::Config::default().doc_font_size
    );
    assert!(a.config.outline_open);
    assert_eq!(a.editor.session().serialize(), document);
}

#[test]
fn settings_controls_clipboard_ime_and_render() {
    let mut a = app_theme(
        Box::new(MemConfig::default()),
        Rc::new(Cell::new(Some(false))),
    );
    a.window_state.test_size = Some((1100, 1100));
    let clipboard = Rc::new(RefCell::new(vec![" 21 ".to_string()]));
    a.ports.clipboard = Box::new(ClipLog(clipboard.clone()));
    let document = a.editor.session().serialize();
    a.open_settings();
    write_evidence(&mut a, "设置页面");
    edit_number(&mut a, crate::i18n::Key::SettingsDocFontSize, "18");
    a.input_state.mods.ctrl = true;
    a.route_key(crate::input::Key::A);
    a.route_key(crate::input::Key::V);
    assert_eq!(
        a.ui_state
            .settings
            .as_ref()
            .unwrap()
            .form
            .number_edit
            .as_ref()
            .unwrap()
            .text,
        "21"
    );
    a.route_key(crate::input::Key::A);
    a.route_key(crate::input::Key::C);
    assert_eq!(clipboard.borrow().last().unwrap(), "21");
    a.route_key(crate::input::Key::X);
    assert!(a
        .ui_state
        .settings
        .as_ref()
        .unwrap()
        .form
        .number_edit
        .as_ref()
        .unwrap()
        .text
        .is_empty());
    a.route_key(crate::input::Key::V);
    clipboard.borrow_mut().clear();
    a.route_key(crate::input::Key::A);
    a.route_key(crate::input::Key::V);
    assert_eq!(
        a.ui_state
            .settings
            .as_ref()
            .unwrap()
            .form
            .number_edit
            .as_ref()
            .unwrap()
            .text,
        "21",
        "空剪贴板不得删除选中值"
    );
    a.input_state.mods.ctrl = false;
    a.ime_commit("20".into());
    assert_eq!(
        a.ui_state
            .settings
            .as_ref()
            .unwrap()
            .form
            .number_edit
            .as_ref()
            .unwrap()
            .text,
        "20"
    );
    write_evidence(&mut a, "数字输入");
    a.route_key(crate::input::Key::Enter);
    let layout = a.settings_layout();
    let settings = a.ui_state.settings.as_mut().unwrap();
    settings.state.focused_field = 0;
    settings.state.on_key(
        &crate::input::Key::Enter,
        Mods::default(),
        &mut settings.form,
        &layout,
    );
    assert!(settings.form.choice_picker.is_some());
    write_evidence(&mut a, "下拉选择");
    a.route_key(crate::input::Key::Escape);
    assert!(a.ui_state.settings.is_some(), "第一次 Esc 只关闭列表");
    a.resolve_settings(BTN_CANCEL);
    assert_eq!(a.editor.session().serialize(), document);
}

fn write_evidence(a: &mut App, name: &str) {
    let Ok(dir) = std::env::var("VEIL_SETTINGS_EVIDENCE") else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let frame = a.render();
    let mut data = Vec::with_capacity(8 + frame.pixels.len() * 4);
    data.extend_from_slice(&frame.width.to_le_bytes());
    data.extend_from_slice(&frame.height.to_le_bytes());
    for pixel in &frame.pixels {
        data.extend_from_slice(&pixel.to_le_bytes());
    }
    std::fs::write(
        std::path::Path::new(&dir).join(format!("{name}.xrgb")),
        data,
    )
    .unwrap();
}
