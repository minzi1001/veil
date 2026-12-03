use super::*;

fn outline_app(scale: f32, dark: bool) -> App {
    let text = (0..40)
        .map(|i| format!("### 修改要点 {i} WIDE WIDE WIDE WIDE WIDE\n\n正文\n\n"))
        .collect::<String>();
    let config = MemConfig::default();
    *config.text.borrow_mut() = Some(format!(
        "outline_open = true\nmode = \"{}\"\n",
        if dark { "dark" } else { "light" }
    ));
    let mut a = app_remote(&text, Box::new(config), RemoteImages::default());
    a.window_state.test_size = Some(((780.0 * scale) as u32, (387.0 * scale) as u32));
    a.on_dpi_changed(scale);
    a.render();
    a.ui_state.outline.last_caret = Some(a.effective_caret());
    a
}

#[test]
fn outline_clip_partial_rows_stay_inside_panel() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for dark in [false, true] {
            let mut a = outline_app(scale, dark);
            let panel = a.outline_rect().unwrap();
            let top = outline::rows_top(panel, scale);
            let bottom = panel.y + panel.h;
            let row_h = outline::ROW_H * scale;
            // 让最后一行的文字基线跨越底边，同时让第一行上溢标题区。
            let scroll = (row_h * 0.65 - (bottom - top) % row_h).rem_euclid(row_h);
            a.ui_state.outline.scroll = scroll;
            let rows =
                outline::visible_rows(panel, a.ui_state.outline.entries.len(), scroll, scale);
            let last = rows.last().unwrap();
            assert!(last.y < bottom && last.y + last.h > bottom);
            a.ui_state.outline.hover = Some(last.index);
            let (width, height) = a.win_size();
            let mut frame = Frame::new(width, height, [19, 37, 53, 255]);
            a.paint_outline(&mut frame);
            for entry in &mut a.ui_state.outline.entries {
                entry.text.clear();
            }
            a.ui_state.chrome.clear_label_cache();
            let mut blank = Frame::new(width, height, [19, 37, 53, 255]);
            a.paint_outline(&mut blank);
            let left = panel.x.round() as u32 + 1;
            let right = panel.x.round() as u32 + panel.w.ceil() as u32 - 1;
            let bottom = (panel.y + panel.h).floor() as u32 - 1;
            let top = top.ceil() as u32;
            let mut ink = 0;
            for y in 0..height {
                for x in 0..width {
                    if frame.get(x, y) != blank.get(x, y) {
                        ink += 1;
                        assert!(
                            x >= left && x < right && y >= top && y < bottom,
                            "scale={scale}, dark={dark}: 条目文字溢出 ({x},{y})"
                        );
                    }
                }
            }
            assert!(ink > 0, "条目仍须绘制");
            frame.fill_rect(0, height as i32 - 1, 1, 1, [255, 0, 0, 255]);
            assert_eq!(
                frame.get(0, height - 1),
                [255, 0, 0, 255],
                "退出大纲绘制后应清除裁切"
            );
            assert_eq!(
                outline::hit_row(
                    panel,
                    a.ui_state.outline.entries.len(),
                    scroll,
                    scale,
                    last.x + 2.0,
                    (last.y + last.h / 2.0).min(bottom as f32 - 1.0)
                ),
                Some(last.index)
            );
        }
    }
}

#[test]
fn outline_clip_preview_and_scroll_to_last_heading() {
    let mut a = outline_app(1.25, false);
    let panel = a.outline_rect().unwrap();
    a.ui_state.outline.scroll = 0.65 * outline::ROW_H * 1.25;
    let frame = a.render();
    if let Ok(dir) = std::env::var("VEIL_OUTLINE_CLIP_EVIDENCE") {
        std::fs::create_dir_all(&dir).unwrap();
        let mut bytes = Vec::with_capacity(8 + frame.pixels.len() * 4);
        bytes.extend_from_slice(&frame.width.to_le_bytes());
        bytes.extend_from_slice(&frame.height.to_le_bytes());
        for p in &frame.pixels {
            bytes.extend_from_slice(&p.to_le_bytes());
        }
        std::fs::write(std::path::Path::new(&dir).join("大纲125.xrgb"), bytes).unwrap();
    }
    let count = a.ui_state.outline.entries.len();
    a.ui_state.outline.scroll = outline::max_scroll(panel, count, 1.25);
    a.render();
    let rows = outline::visible_rows(panel, count, a.ui_state.outline.scroll, 1.25);
    let last = rows.last().unwrap();
    assert_eq!(last.index, count - 1);
    assert!((last.y + last.h - panel.y - panel.h).abs() < 1.0);
    let offset = a.ui_state.outline.entries[last.index].start;
    click_at(&mut a, last.x + 4.0, last.y + last.h / 2.0);
    assert_eq!(a.editor.caret(), offset);
    assert!(!a.editor.is_dirty());
}
