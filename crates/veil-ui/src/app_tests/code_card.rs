use super::*;
use crate::view::{BlockLayout, LayoutEngine};

fn layout(
    engine: &mut LayoutEngine,
    kind: BlockKind,
    text: &str,
    width: f32,
    active: bool,
    source: bool,
) -> BlockLayout {
    engine.layout_block(
        kind,
        text,
        veil_core::Range {
            start: 0,
            end: text.len(),
        },
        &[],
        width,
        if active { 0 } else { usize::MAX },
        &[],
        source,
    )
}

#[test]
fn code_card_logical_numbers_skip_fences_and_survive_wrapping() {
    let mut engine = LayoutEngine::new();
    for (text, expected) in [
        ("```rust\na\n\nb\n```\n", vec![1, 2, 3]),
        ("~~~rust\na\n\nb\n~~~\n", vec![1, 2, 3]),
        ("```rust\r\na\r\n\r\nb\r\n```\r\n", vec![1, 2, 3]),
        ("```rust\na\n\n", vec![1, 2]),
        ("```\n```\n", vec![]),
        ("```", vec![]),
    ] {
        for active in [false, true] {
            let l = layout(
                &mut engine,
                BlockKind::FencedCode(Some("rust".into())),
                text,
                240.0,
                active,
                false,
            );
            assert_eq!(
                l.code_line_numbers()
                    .iter()
                    .map(|n| n.0)
                    .collect::<Vec<_>>(),
                expected,
                "{text:?} active={active}"
            );
        }
    }
    let text = format!("```\n{}\nsecond\n```\n", "abcdefghij".repeat(40));
    let l = layout(
        &mut engine,
        BlockKind::FencedCode(None),
        &text,
        160.0,
        false,
        false,
    );
    assert_eq!(
        l.code_line_numbers()
            .iter()
            .map(|n| n.0)
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert!(
        l.code_line_numbers()[1].1 - l.code_line_numbers()[0].1 > 2.0 * engine.doc_line_height()
    );
    let l = layout(
        &mut engine,
        BlockKind::IndentedCode,
        "    a\n\n    b\n",
        200.0,
        false,
        false,
    );
    assert_eq!(
        l.code_line_numbers()
            .iter()
            .map(|n| n.0)
            .collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    for kind in [
        BlockKind::Paragraph,
        BlockKind::Mermaid,
        BlockKind::FencedCode(Some("mermaid".into())),
    ] {
        assert!(layout(
            &mut engine,
            kind,
            "```mermaid\ngraph TD\n```\n",
            200.0,
            false,
            false
        )
        .code_gutter
        .is_none());
    }
    assert!(layout(
        &mut engine,
        BlockKind::FencedCode(None),
        "```\na\n```\n",
        200.0,
        false,
        true
    )
    .code_gutter
    .is_none());
}

#[test]
fn code_card_gutter_preserves_raster_caret_hit_and_selection() {
    let mut engine = LayoutEngine::new();
    let text = "```rust\nlet alpha = 12;\nlet beta = 34;\n```\n";
    for scale in [1.0, 1.5, 2.0] {
        engine.set_scale(scale);
        let l = layout(
            &mut engine,
            BlockKind::FencedCode(Some("rust".into())),
            text,
            480.0 * scale,
            true,
            false,
        );
        assert!(l.text_inset() >= 25.0 * scale);
        for needle in ["let alpha", "alpha", "12", "let beta", "beta", "34"] {
            let offset = text.find(needle).unwrap();
            let (x, y, h) = engine.caret_xy(&l, offset);
            assert!(x >= l.text_inset());
            assert_eq!(engine.hit(&l, x + 0.1, y + h * 0.5), offset);
            let rects = engine.selection_rects(&l, offset, offset + needle.len());
            assert!(!rects.is_empty());
            assert!(rects.iter().all(|r| r.0 >= l.text_inset() && r.2 > 0.0));
        }
        let (px, w, h) = engine.rasterize(&l, [0, 0, 0]);
        let inset = l.text_inset() as usize;
        assert!((0..h as usize).all(|y| (0..inset).all(|x| px[(y * w as usize + x) * 4 + 3] == 0)));
        assert!(px.chunks_exact(4).any(|p| p[3] > 0));
        let windowed = engine.rasterize_windowed(&l, [0, 0, 0], 0, h);
        assert_eq!((px, w, h), windowed);
    }
}

const SAMPLE: &str = "# Release 编译（2026-12-02）\n\n已成功生成 `target/release/veil.exe`，包含默认的离线 Mermaid 功能。\n\n```powershell\n$env:RC_EXE = 'D:\\Windows Kits\\10\\bin\\10.0.26100.0\\x64\\rc.exe'\ncargo +stable build -p veil --release --locked\n```\n\nWindows SDK 安装在 D 盘，指定现有 `RC_EXE` 后完成图标及版本资源编译。\n";

#[test]
fn code_card_full_width_numbers_header_and_copy_render() {
    for dark in [false, true] {
        for scale in [1.0, 1.5, 2.0] {
            let config = MemConfig::default();
            *config.text.borrow_mut() = Some(format!(
                "mode = \"{}\"\ndoc_margin = \"full\"\n",
                if dark { "dark" } else { "light" }
            ));
            let mut a = app_remote(SAMPLE, Box::new(config), RemoteImages::default());
            a.input_state.scale = scale;
            a.window_state.test_size = Some(((1100.0 * scale) as u32, (700.0 * scale) as u32));
            a.ensure_layouts_all();
            let id = block_id_of(&a, |kind| matches!(kind, BlockKind::FencedCode(_)));
            let header = a
                .code_header_layout(a.index.blocks.iter().find(|g| g.id == id).unwrap())
                .unwrap();
            let (pixels, frame_width) = {
                let frame = a.render();
                if scale == 1.0 {
                    write_evidence(
                        frame,
                        if dark {
                            "深色代码块"
                        } else {
                            "浅色代码块"
                        },
                    );
                }
                (frame.pixels.clone(), frame.width as usize)
            };
            let after = a
                .code_header_layout(a.index.blocks.iter().find(|g| g.id == id).unwrap())
                .unwrap();
            assert_eq!(
                (header.button.x, header.button.w),
                (after.button.x, after.button.w)
            );
            let header = after;
            assert!(
                (header.button.x + header.button.w
                    - (a.content_x() + a.content_width() - crate::tokens::doc::CODE_PAD_X * scale))
                    .abs()
                    < 1.0
            );
            let l = &a.cache.layouts[&id];
            let numbers = l.code_line_numbers();
            assert_eq!(numbers.iter().map(|n| n.0).collect::<Vec<_>>(), vec![1, 2]);
            let g = a.index.blocks.iter().find(|g| g.id == id).unwrap();
            let sy = (a.viewport().y + g.top - a.window_state.scroll_y) as i32;
            let y = (sy as f32 + numbers[0].1 + numbers[0].2 / 2.0) as usize;
            let x = (a.content_x() + a.content_width() - 8.0 * scale) as usize;
            let bg = crate::tokens::palette::code_bg(&a.input_state.theme);
            let bg = (bg[0] as u32) << 16 | (bg[1] as u32) << 8 | bg[2] as u32;
            assert_eq!(
                pixels[y * frame_width + x] & 0xffffff,
                bg,
                "短代码右侧也铺底色"
            );
            for (_, top, height) in numbers {
                let y0 = (sy as f32 + top) as usize;
                let y1 = (sy as f32 + top + height) as usize;
                let x0 = a.content_x() as usize + 3;
                let x1 = (a.content_x() + l.text_inset() - 5.0 * scale) as usize;
                assert!(
                    (y0..y1)
                        .any(|y| (x0..x1).any(|x| pixels[y * frame_width + x] & 0xffffff != bg)),
                    "行号应实际绘制"
                );
            }
            let clipboard = Rc::new(RefCell::new(Vec::new()));
            a.ports.clipboard = Box::new(ClipLog(clipboard.clone()));
            a.input_state.mouse = PhysicalPosition::new(
                (header.button.x + header.button.w / 2.0) as f64,
                (header.button.y + header.button.h / 2.0) as f64,
            );
            assert!(a.try_copy_code_block());
            assert_eq!(clipboard.borrow()[0], "$env:RC_EXE = 'D:\\Windows Kits\\10\\bin\\10.0.26100.0\\x64\\rc.exe'\ncargo +stable build -p veil --release --locked");
            assert_eq!(a.editor.session().serialize(), SAMPLE);
            assert!(!a.editor.is_dirty());
            a.toggle_source_mode();
            a.ensure_layouts_all();
            assert!(a
                .index
                .blocks
                .iter()
                .all(|g| a.cache.layouts[&g.id].code_gutter.is_none()));
        }
    }
}

#[test]
fn code_card_multidigit_narrow_and_scroll() {
    let text = format!(
        "before\n\n```\n{}\n```\n\nafter\n",
        (1..=120)
            .map(|n| format!("line_{n}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let mut a = app_remote(
        &text,
        Box::new(MemConfig::default()),
        RemoteImages::default(),
    );
    a.window_state.test_size = Some((340, 360));
    a.render();
    let id = block_id_of(&a, |kind| matches!(kind, BlockKind::FencedCode(_)));
    let l = &a.cache.layouts[&id];
    assert_eq!(l.code_line_numbers().last().unwrap().0, 120);
    assert!(l.text_inset() > 45.0);
    let (_, line_top, _) = l.code_line_numbers()[59];
    let g = a.index.blocks.iter().find(|g| g.id == id).unwrap();
    a.window_state.scroll_y = g.top + line_top;
    a.render();
    assert!(a
        .code_header_layout(a.index.blocks.iter().find(|g| g.id == id).unwrap())
        .is_none());
    let l = &a.cache.layouts[&id];
    assert_eq!(l.code_line_numbers()[59].0, 60, "滚动后不重置编号");
    assert_eq!(a.editor.session().serialize(), text);
}

fn write_evidence(frame: &crate::view::Frame, name: &str) {
    let Ok(dir) = std::env::var("VEIL_CODE_CARD_EVIDENCE") else {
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
