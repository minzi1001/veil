use super::*;
use crate::view::settings::{FieldValue, FontSelection, BTN_CANCEL, BTN_OK};

fn choose_font(a: &mut App, name: &str) {
    let field = a
        .ui_state
        .settings
        .as_mut()
        .unwrap()
        .form
        .fields
        .iter_mut()
        .find(|f| f.label == crate::i18n::Key::SettingsDocFontFamily)
        .unwrap();
    field.value = FieldValue::FontFamily(FontSelection::Installed {
        name: name.into(),
        cjk: true,
    });
}

#[test]
fn unified_font_settings_apply_cancel_reload_and_relayout() {
    let text = "正文 Body `行内代码 Code`\n\n# 标题 Heading\n\n> 引用 Quote\n\n```rust\nlet value = 42; // 中文\n```\n";
    let config = MemConfig::default();
    *config.text.borrow_mut() = Some("doc_font_face = \"SimSun\"\n".into());
    let saved = config.text.clone();
    let mut a = app_remote(text, Box::new(config), RemoteImages::default());
    a.window_state.test_size = Some((1000, 650));
    a.render();
    let id = block_id_of(&a, |k| matches!(k, BlockKind::FencedCode(_)));
    let before = a.cache.rasters[&id].value.clone();
    a.open_settings();
    choose_font(&mut a, "Microsoft YaHei");
    a.resolve_settings(BTN_CANCEL);
    assert_eq!(a.config.doc_font_face.as_deref(), Some("SimSun"));
    a.open_settings();
    choose_font(&mut a, "Microsoft YaHei");
    a.resolve_settings(BTN_OK);
    a.render();
    assert_eq!(a.engine.doc_face(), Some("Microsoft YaHei"));
    assert_ne!(
        a.cache.rasters[&id].value, before,
        "无需重启，代码块立即更换字体"
    );
    assert_eq!(a.editor.session().serialize(), text);
    assert!(!a.editor.is_dirty());
    let stored = saved.borrow().clone().unwrap();
    assert_eq!(
        theme::parse_config(&stored).config.doc_font_face.as_deref(),
        Some("Microsoft YaHei")
    );
    let config = MemConfig::default();
    *config.text.borrow_mut() = Some(stored);
    let a = app_remote(text, Box::new(config), RemoteImages::default());
    assert_eq!(a.engine.doc_face(), Some("Microsoft YaHei"));
}
