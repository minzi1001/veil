use super::*;
use crate::view::settings::{BTN_CANCEL, BTN_OK, BTN_RESET_DEFAULTS};

#[test]
fn text_width_config_defaults_bounds_and_preserving_save() {
    assert_eq!(theme::parse_config("").config.doc_max_width, 640);
    for (input, expected) in [
        (-1, 640),
        (639, 640),
        (640, 640),
        (957, 957),
        (1280, 1280),
        (i64::MAX, 1280),
    ] {
        let parsed = theme::parse_config(&format!("doc_max_width = {input}\n"));
        assert_eq!(parsed.config.doc_max_width, expected);
        assert_eq!(parsed.ignored, 0);
        let original = "# personal\ncustom_key = 'keep'\nmode = 'light'\n";
        let saved = parsed.config.to_toml_preserving(Some(original));
        assert!(saved.contains("# personal") && saved.contains("custom_key = 'keep'"));
        assert_eq!(theme::parse_config(&saved).config.doc_max_width, expected);
        assert_eq!(
            theme::parse_config(&parsed.config.to_toml())
                .config
                .doc_max_width,
            expected
        );
    }
    for raw in ["'wide'", "nan", "inf", "true", "960.5"] {
        let parsed = theme::parse_config(&format!("doc_max_width = {raw}\n"));
        assert_eq!(parsed.ignored, 1);
        assert_eq!(parsed.config.doc_max_width, 640);
    }
}

fn edit_width(a: &mut App, value: &str) {
    let settings = a.ui_state.settings.as_mut().unwrap();
    let i = settings
        .form
        .fields
        .iter()
        .position(|f| f.label == crate::i18n::Key::SettingsDocMaxWidth)
        .unwrap();
    settings.state.focused_field = i;
    settings.state.focused_button = None;
    settings.form.begin_number(i);
    a.route_key(Key::Text(value.into()));
}

#[test]
fn text_width_settings_apply_cancel_reset_reload_and_reflow() {
    let text = format!(
        "# Width\n\n{}\n\n```rust\nlet value = 1;\n```\n",
        "正文宽度 long paragraph text ".repeat(70)
    );
    let cfg = MemConfig::default();
    let saved = cfg.text.clone();
    let mut a = app_remote(&text, Box::new(cfg), RemoteImages::default());
    a.window_state.test_size = Some((1700, 1000));
    a.render();
    assert_eq!(a.content_width(), 640.0);
    let id = block_id_of(&a, |k| matches!(k, BlockKind::Paragraph));
    let before = a.cache.layouts[&id].height;
    a.open_settings();
    edit_width(&mut a, "960");
    a.resolve_settings(BTN_CANCEL);
    assert_eq!(a.content_width(), 640.0);
    a.open_settings();
    edit_width(&mut a, "960");
    a.resolve_settings(BTN_OK);
    a.render();
    assert_eq!(a.config.doc_max_width, 960);
    assert_eq!(a.content_width(), 960.0);
    assert!(a.cache.layouts[&id].height < before, "增宽立即减少折行");
    let raw = saved.borrow().clone().unwrap();
    assert!(raw.contains("doc_max_width = 960"));
    let cfg = MemConfig::default();
    *cfg.text.borrow_mut() = Some(raw);
    let mut reopened = app_remote(&text, Box::new(cfg), RemoteImages::default());
    reopened.window_state.test_size = Some((1700, 1000));
    assert_eq!(reopened.content_width(), 960.0);
    a.open_settings();
    edit_width(&mut a, "99999");
    a.resolve_settings(BTN_OK);
    assert_eq!(a.config.doc_max_width, 1280);
    a.open_settings();
    a.resolve_settings(BTN_RESET_DEFAULTS);
    a.resolve_settings(BTN_OK);
    assert_eq!(a.config.doc_max_width, 640);
    assert_eq!(a.editor.session().serialize(), text);
    assert!(!a.editor.is_dirty());
}

#[test]
fn text_width_dpi_panels_narrow_and_full_mode() {
    let mut a = app_remote(
        "# 标题\n\n正文\n",
        Box::new(MemConfig::default()),
        RemoteImages::default(),
    );
    for scale in [1.0, 1.25, 1.5, 2.0] {
        a.window_state.test_size = Some(((2000.0 * scale) as u32, (850.0 * scale) as u32));
        a.on_dpi_changed(scale);
        for width in [640, 960, 1280] {
            a.config.doc_max_width = width;
            a.refresh_settings_effects();
            assert!((a.content_width() - width as f32 * scale).abs() < 0.01);
            a.toggle_outline();
            assert!((a.content_width() - width as f32 * scale).abs() < 0.01);
            a.toggle_outline();
        }
        a.window_state.test_size = Some(((800.0 * scale) as u32, (600.0 * scale) as u32));
        a.refresh_settings_effects();
        assert!(a.content_width() < 800.0 * scale);
        a.toggle_outline();
        let panel = a.outline_rect().unwrap();
        assert!(a.content_x() + a.content_width() <= panel.x);
        a.toggle_outline();
        a.config.doc_margin = theme::DocMargin::Full;
        a.refresh_settings_effects();
        let full = a.content_width();
        a.config.doc_max_width = 640;
        a.refresh_settings_effects();
        assert_eq!(a.content_width(), full);
        a.config.doc_margin = theme::DocMargin::Standard;
    }
}

#[test]
fn text_width_input_steps_and_preview() {
    let text = format!(
        "# 正文宽度设置\n\n{}\n\n```rust\nlet width = 1280;\n```\n",
        "调整正文宽度后，正文与代码块会立即重新排版。 ".repeat(30)
    );
    let mut a = app_remote(
        &text,
        Box::new(MemConfig::default()),
        RemoteImages::default(),
    );
    a.window_state.test_size = Some((1500, 900));
    write_evidence(&mut a, "宽度640");
    a.open_settings();
    edit_width(&mut a, "0");
    a.route_key(Key::Enter);
    a.route_key(Key::Down);
    a.resolve_settings(BTN_OK);
    assert_eq!(a.config.doc_max_width, 640);
    a.open_settings();
    edit_width(&mut a, "957");
    a.route_key(Key::Enter);
    a.route_key(Key::Up);
    a.resolve_settings(BTN_OK);
    assert_eq!(a.config.doc_max_width, 967, "输入可用任意整数，步进为10");
    a.open_settings();
    edit_width(&mut a, "1280");
    a.route_key(Key::Enter);
    a.route_key(Key::Up);
    a.resolve_settings(BTN_OK);
    assert_eq!(a.config.doc_max_width, 1280);
    write_evidence(&mut a, "宽度1280");
    a.open_settings();
    write_evidence(&mut a, "设置页面");
    a.resolve_settings(BTN_CANCEL);
}

fn write_evidence(a: &mut App, name: &str) {
    let Ok(dir) = std::env::var("VEIL_TEXT_WIDTH_EVIDENCE") else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let frame = a.render();
    let mut bytes = Vec::with_capacity(8 + frame.pixels.len() * 4);
    bytes.extend_from_slice(&frame.width.to_le_bytes());
    bytes.extend_from_slice(&frame.height.to_le_bytes());
    for p in &frame.pixels {
        bytes.extend_from_slice(&p.to_le_bytes());
    }
    std::fs::write(
        std::path::Path::new(&dir).join(format!("{name}.xrgb")),
        bytes,
    )
    .unwrap();
}
