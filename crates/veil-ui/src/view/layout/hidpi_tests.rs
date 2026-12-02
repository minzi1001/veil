use super::*;
use crate::view::Frame;

#[test]
fn hidpi_overlapping_glyphs_keep_straight_alpha() {
    use super::layout_engine::composite_glyph;
    let mut pixel = [0; 4];
    composite_glyph(&mut pixel, Color::rgba(240, 120, 60, 128));
    assert_eq!(pixel, [240, 120, 60, 128]);
    composite_glyph(&mut pixel, Color::rgba(30, 90, 210, 128));
    assert_eq!(pixel, [100, 100, 160, 192]);
    composite_glyph(&mut pixel, Color::rgba(255, 255, 255, 0));
    assert_eq!(pixel, [100, 100, 160, 192]);
    composite_glyph(&mut pixel, Color::rgba(7, 8, 9, 255));
    assert_eq!(pixel, [7, 8, 9, 255]);
}

#[test]
fn hidpi_text_edges_keep_straight_color_and_blend_once() {
    let mut engine = LayoutEngine::new();
    for scale in [1.25, 1.0, 1.5, 1.75, 2.0] {
        engine.set_scale(scale);
        let l = engine.layout_ui("界面清晰度 Clear text 125%");
        for fg in [[220, 220, 220], [30, 30, 30], [61, 143, 225]] {
            let (px, w, h) = engine.rasterize(&l, fg);
            assert!(px.chunks_exact(4).any(|p| p[3] > 0 && p[3] < 255));
            for p in px.chunks_exact(4).filter(|p| p[3] > 0) {
                assert_eq!(&p[..3], &fg, "{scale}: 抗锯齿覆盖率不得预先乘进 RGB");
            }
            for bg in [[255, 255, 255, 255], [30, 30, 30, 255]] {
                let mut frame = Frame::new(w, h, bg);
                frame.blit(&px, w, h, 0, 0);
                for (i, p) in px.chunks_exact(4).enumerate() {
                    let actual = frame.get(i as u32 % w, i as u32 / w);
                    for ch in 0..3 {
                        let a = u32::from(p[3]);
                        let want = (u32::from(fg[ch]) * a + u32::from(bg[ch]) * (255 - a)) / 255;
                        assert_eq!(actual[ch], want as u8);
                    }
                }
            }
        }
    }
}
