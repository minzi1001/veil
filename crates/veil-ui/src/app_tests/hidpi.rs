use super::*;

const DOC: &str = "# 125% 高清文字 · HiDPI\n\n正文：中文、English、0123456789。`行内代码 code`\n\n> 引用文字：字体按实际像素排版。\n\n```rust\nlet value = 125; // 代码高亮\nprintln!(\"清晰文字 HiDPI\");\n```\n\n| 表格 | 内容 |\n| --- | --- |\n| Font | 中文 Text |\n";

#[test]
fn hidpi_render_physical_pixels_matrix() {
    for dark in [false, true] {
        let config = MemConfig::default();
        *config.text.borrow_mut() = Some(format!("mode = \"{}\"\ndoc_font_face = \"Maple Mono NF CN\"\ndoc_font_size = 15\ndoc_line_height = 20\n", if dark { "dark" } else { "light" }));
        let mut a = app_remote(DOC, Box::new(config), RemoteImages::default());
        a.editor.set_caret(DOC.len());
        for dpi in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let size = ((1000.0 * dpi) as u32, (650.0 * dpi) as u32);
            a.window_state.test_size = Some(size);
            a.on_dpi_changed(dpi);
            let frame = a.render();
            assert_eq!((frame.width, frame.height), size, "输出一对一物理像素");
            if dpi == 1.25 {
                write_evidence(frame, if dark { "125-深色" } else { "125-浅色" });
            }
            assert_eq!(a.editor.session().serialize(), DOC);
            assert!(!a.editor.is_dirty());
        }
    }
}

#[test]
fn hidpi_monitor_change_rebuilds_text_and_labels_and_preserves_user_zoom() {
    let mut a = app_remote(DOC, Box::new(MemConfig::default()), RemoteImages::default());
    a.window_state.test_size = Some((1000, 650));
    a.render();
    let old_label = a
        .ui_state
        .chrome
        .labels
        .get_or_insert(&mut a.engine, "菜单 Menu", [220; 3], 1.0)
        .unwrap()
        .clone();
    let id = block_id_of(&a, |k| matches!(k, BlockKind::FencedCode(_)));
    let old_code = a.cache.rasters[&id].value.clone();
    a.set_user_zoom(1.2);
    for dpi in [1.25, 2.0, 1.0, 1.75, 1.25] {
        a.window_state.test_size = Some(((1000.0 * dpi) as u32, (650.0 * dpi) as u32));
        a.on_dpi_changed(dpi);
        let scale = dpi * 1.2;
        assert_eq!(a.input_state.user_zoom, 1.2);
        assert_eq!(a.input_state.dpi_scale, dpi);
        assert!((a.input_state.scale - scale).abs() < 0.0001);
        assert!(a.ui_state.chrome.labels.is_empty(), "DPI 切换清除旧标签");
        assert!((a.engine.scale_factor() - scale).abs() < 0.0001);
        let label = a
            .ui_state
            .chrome
            .labels
            .get_or_insert(&mut a.engine, "菜单 Menu", [220; 3], scale)
            .unwrap();
        assert!((label.h as f32 - old_label.h as f32 * scale).abs() <= 2.0);
        a.render();
        assert_ne!(
            a.cache.rasters[&id].value, old_code,
            "不能沿用 100% 的代码文字位图"
        );
    }
    assert_eq!(a.editor.session().serialize(), DOC);
    assert!(!a.editor.is_dirty());
}

fn write_evidence(frame: &crate::view::Frame, name: &str) {
    let Ok(dir) = std::env::var("VEIL_HIDPI_EVIDENCE") else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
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
