use super::*;

#[test]
fn unified_font_presets_and_explicit_face_cover_code_and_styles() {
    for (preset, face, expected) in [
        (DocFontFamily::Sans, None, Family::Name("Microsoft YaHei")),
        (DocFontFamily::Serif, None, Family::Name("SimSun")),
        (DocFontFamily::Mono, None, Family::Monospace),
        (
            DocFontFamily::Serif,
            Some("Maple Mono NF CN"),
            Family::Name("Maple Mono NF CN"),
        ),
    ] {
        for kind in [
            BlockKind::Paragraph,
            BlockKind::BlockQuote,
            BlockKind::AtxHeading(1),
            BlockKind::SetextHeading(2),
            BlockKind::FencedCode(Some("rust".into())),
            BlockKind::IndentedCode,
            BlockKind::HtmlBlock,
            BlockKind::Table,
        ] {
            let st = Style {
                mono: true,
                bold: true,
                italic: true,
                color: Some([1, 2, 3]),
                ..Style::default()
            };
            let a = attrs_of(kind, st, [4, 5, 6], preset, face, Some("Consolas"), 16.0);
            assert_eq!(a.family, expected);
            assert_eq!(a.weight, Weight::BOLD);
            assert_eq!(a.style, FontStyle::Italic);
            assert_eq!(a.color_opt, Some(Color::rgb(1, 2, 3)));
        }
        let a = attrs_of_plain(
            Style::default(),
            [0, 0, 0],
            doc_family(preset, face),
            Some("Consolas"),
            16.0,
        );
        assert_eq!(a.family, expected);
        assert_eq!(a.weight, Weight::NORMAL);
    }
    let code = attrs_of(
        BlockKind::FencedCode(None),
        Style::default(),
        [0, 0, 0],
        DocFontFamily::System,
        None,
        Some("Consolas"),
        16.0,
    );
    assert_eq!(
        code.family,
        Family::Name("Consolas"),
        "未指定字体时保留默认等宽"
    );
}

fn assert_family(engine: &LayoutEngine, buffer: &Buffer, family: &str) {
    let mut count = 0;
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            if run.text[glyph.start..glyph.end]
                .chars()
                .all(char::is_whitespace)
            {
                continue;
            }
            let face = engine.font_system.db().face(glyph.font_id).unwrap();
            assert!(
                face.families.iter().any(|(name, _)| name == family),
                "字形 {:?} 字重 {:?} 实际字形族 {:?}，预期 {family}",
                &run.text[glyph.start..glyph.end],
                glyph.font_weight,
                face.families
            );
            assert_ne!(glyph.glyph_id, 0);
            count += 1;
        }
    }
    assert!(count > 0);
}

#[test]
fn unified_font_actual_glyphs_follow_selection_in_all_document_text() {
    let text = "# 标题 Heading\n\n正文 Body `引用 Code`\n\n> 引用 Quote `代码 Code`\n\n```rust\nlet value = 42; // 中文\n```\n\n    缩进 Code\n";
    let session = veil_core::Session::open(text);
    let mut engine = LayoutEngine::new();
    for scale in [1.0, 1.5, 2.0] {
        engine.set_scale(scale);
        for family in ["SimSun", "Microsoft YaHei", "Maple Mono NF CN"] {
            engine.set_doc_typography(16.0, 24.0, DocFontFamily::System, Some(family));
            for (id, kind, range) in session.blocks() {
                let inlines = session.block_inlines(id).unwrap();
                let l = engine.layout_block(
                    kind.clone(),
                    &text[range.start..range.end],
                    range,
                    &inlines,
                    800.0 * scale,
                    usize::MAX,
                    &[],
                    false,
                );
                assert_family(&engine, &l.buffer, family);
                if matches!(kind, BlockKind::FencedCode(_)) {
                    assert_eq!(l.code_line_numbers().len(), 1);
                    let (x, y, h) = engine.caret_xy(&l, 12);
                    assert_eq!(engine.hit(&l, x + 0.1, y + h / 2.0), 12);
                }
            }
            let styles = [(
                0,
                "表格 Code".len(),
                Style {
                    mono: true,
                    ..Style::default()
                },
            )];
            for bold in [false, true] {
                let (buffer, _, _) = engine.shape_cell(
                    Metrics::new(16.0 * scale, 24.0 * scale),
                    "表格 Code",
                    Some(&styles),
                    bold,
                    Some(160.0 * scale),
                    veil_core::CellAlign::Left,
                    [0, 0, 0],
                );
                assert_family(&engine, &buffer, family);
            }
            engine.set_plain_lines(true);
            let l = engine.layout_block(
                BlockKind::Paragraph,
                "源码 Source",
                Range::new(0, "源码 Source".len()),
                &[],
                400.0,
                0,
                &[],
                true,
            );
            assert_family(&engine, &l.buffer, family);
            engine.set_plain_lines(false);
        }
    }
    assert_eq!(session.serialize(), text);
}
