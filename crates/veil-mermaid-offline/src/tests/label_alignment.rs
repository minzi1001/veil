use super::support::{has_class, write_png_evidence};
use crate::engine::Session;

const STATE_SOURCE: &str = "stateDiagram-v2
    [*] --> Idle
    Idle --> WaitingForHostExit: 点击切换并启动
    WaitingForHostExit --> Idle: 取消等待
    WaitingForHostExit --> Validating: Host 已退出
    Validating --> WaitingForHostExit: Host 再次出现
    Validating --> Applying: 校验通过且最终复检无 Host
    Validating --> Failed: SQL 或项目身份校验失败
    Applying --> StartingHost: 写入完成且读回一致
    Applying --> Failed: 写入失败或完成状态不确定
    StartingHost --> Started: 客户端启动成功
    StartingHost --> LaunchFailed: 启动失败
    Started --> [*]";

#[test]
fn label_alignment_state_screenshot() {
    let mut session = Session::new().unwrap();
    for dark in [false, true] {
        let svg = session.render(STATE_SOURCE, dark).unwrap();
        write_evidence(&svg, if dark { "state-dark" } else { "state" }, dark);
        assert_label_alignment(&svg, 10);
    }
}

#[test]
fn label_alignment_multiline_and_related_diagrams() {
    let mut session = Session::new().unwrap();
    for (name, source, count) in [
        (
            "flowchart",
            "flowchart TD\n A[开始] -->|中文标签<br/>Host ready| B[结束]",
            1,
        ),
        ("class", "classDiagram\n Animal --> Dog : 中文说明 Host", 1),
        ("er", "erDiagram\n CUSTOMER ||--o{ ORDER : places", 1),
    ] {
        for dark in [false, true] {
            let svg = session.render(source, dark).unwrap();
            if name == "flowchart" {
                let doc = roxmltree::Document::parse(&svg).unwrap();
                let label = doc
                    .descendants()
                    .find(|n| has_class(*n, "edgeLabel"))
                    .unwrap();
                assert!(
                    label
                        .descendants()
                        .filter(|n| has_class(*n, "text-outer-tspan"))
                        .count()
                        >= 2
                );
            }
            write_evidence(
                &svg,
                &format!("{name}-{}", if dark { "dark" } else { "light" }),
                dark,
            );
            assert_label_alignment(&svg, count);
        }
    }
}

fn write_evidence(svg: &str, name: &str, dark: bool) {
    if let Ok(dir) = std::env::var("VEIL_LABEL_EVIDENCE") {
        let dir = std::path::Path::new(&dir);
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(format!("{name}.svg")), svg).unwrap();
        write_png_evidence(dir, name, svg, Some(if dark { [30; 3] } else { [255; 3] }));
    }
}

fn assert_label_alignment(svg: &str, expected: usize) {
    let doc = roxmltree::Document::parse(svg).unwrap();
    let mut inserts = Vec::new();
    let mut count = 0;
    for label in doc
        .descendants()
        .filter(|node| has_class(*node, "edgeLabel"))
    {
        let Some(rect) = label
            .descendants()
            .find(|node| node.tag_name().name() == "rect" && has_class(*node, "background"))
        else {
            continue;
        };
        let text = label
            .descendants()
            .find(|node| node.tag_name().name() == "text")
            .unwrap();
        for (node, kind) in [(rect, "box"), (text, "text")] {
            inserts.push((
                node.range().start + 1 + node.tag_name().name().len(),
                format!(" id=\"alignment-{kind}-{count}\""),
            ));
        }
        count += 1;
    }
    assert_eq!(count, expected);
    let mut annotated = svg.to_string();
    inserts.sort_by_key(|(offset, _)| std::cmp::Reverse(*offset));
    for (offset, value) in inserts {
        annotated.insert_str(offset, &value);
    }
    let mut options = resvg::usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_str(&annotated, &options).unwrap();
    for i in 0..count {
        let background = tree
            .node_by_id(&format!("alignment-box-{i}"))
            .unwrap()
            .abs_bounding_box()
            .unwrap();
        let resvg::usvg::Node::Text(text) =
            tree.node_by_id(&format!("alignment-text-{i}")).unwrap()
        else {
            panic!("missing text")
        };
        let ink = text.flattened().abs_bounding_box().unwrap();
        assert!(
            ink.left() >= background.left() - 1.0 && ink.right() <= background.right() + 1.0,
            "label {i}: glyph width {ink:?} outside background {background:?}"
        );
        assert!(
            ink.top() >= background.top() - 1.0 && ink.bottom() <= background.bottom() + 1.0,
            "label {i}: glyphs {ink:?} outside background {background:?}"
        );
        assert!(
            ((ink.left() + ink.right()) - (background.left() + background.right())).abs() / 2.0
                < 4.0,
            "label {i}: text and background are not horizontally centered: {ink:?} / {background:?}"
        );
        assert!(
            ((ink.top() + ink.bottom()) - (background.top() + background.bottom())).abs() / 2.0
                < 3.0,
            "label {i}: text and background are not vertically centered: {ink:?} / {background:?}"
        );
    }
}
