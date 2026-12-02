use super::*;

#[test]
fn outline_config_defaults_validates_and_round_trips() {
    let legacy = theme::parse_config("mode = \"light\"\n");
    assert!(!legacy.config.outline_open);
    assert_eq!(legacy.ignored, 0);
    for value in ["\"true\"", "1"] {
        let parsed = theme::parse_config(&format!("outline_open = {value}\n"));
        assert!(!parsed.config.outline_open);
        assert_eq!(parsed.ignored, 1);
    }
    for open in [true, false] {
        let cfg = theme::Config {
            outline_open: open,
            ..theme::Config::default()
        };
        for text in [
            cfg.to_toml(),
            cfg.to_toml_preserving(Some("# keep\noutline_open = false # state\ncustom = 42\n")),
        ] {
            assert_eq!(theme::parse_config(&text).config, cfg);
            assert_eq!(text.matches("outline_open =").count(), 1);
        }
        let preserved = cfg.to_toml_preserving(Some("# keep\ncustom = 42\n"));
        assert!(preserved.contains("# keep\ncustom = 42"));
        assert_eq!(theme::parse_config(&preserved).config, cfg);
    }
}

#[test]
fn outline_toggle_persists_and_restores_headings_on_restart() {
    let config = MemConfig::default();
    let text = config.text.clone();
    let saves = config.saves.clone();
    let document = "# One\n\n## Two\n";
    let mut a = app_remote(document, Box::new(config), RemoteImages::default());
    assert!(!a.ui_state.outline.open);
    a.toggle_outline();
    assert!(
        theme::parse_config(text.borrow().as_ref().unwrap())
            .config
            .outline_open
    );
    drop(a);

    let mut restarted = app_remote(
        document,
        Box::new(MemConfig {
            text: text.clone(),
            saves: saves.clone(),
        }),
        RemoteImages::default(),
    );
    assert!(restarted.ui_state.outline.open);
    assert_eq!(restarted.ui_state.outline.entries.len(), 2);
    assert_eq!(restarted.ui_state.outline.entries[0].text, "One");
    assert_eq!(saves.borrow().len(), 1, "启动恢复不应写盘");
    restarted.close_top_panel();
    assert!(
        !theme::parse_config(text.borrow().as_ref().unwrap())
            .config
            .outline_open
    );
    drop(restarted);

    let closed = app_remote(
        document,
        Box::new(MemConfig { text, saves }),
        RemoteImages::default(),
    );
    assert!(!closed.ui_state.outline.open);
    assert!(closed.ui_state.outline.entries.is_empty());
}

#[test]
fn outline_save_merges_latest_config_and_other_saves_keep_outline() {
    let config = MemConfig::default();
    let text = config.text.clone();
    let mut a = app_theme(Box::new(config), Rc::new(Cell::new(Some(false))));
    *text.borrow_mut() = Some("# keep\nmode = \"dark\"\ncustom = 42\nwindow_width = 800\nwindow_height = 600\nwindow_x = 10\nwindow_y = 20\n".into());
    a.toggle_outline();
    let saved = text.borrow().clone().unwrap();
    let cfg = theme::parse_config(&saved).config;
    assert!(cfg.outline_open);
    assert_eq!(cfg.mode, ThemeMode::Dark);
    assert_eq!(cfg.window.unwrap().width, 800);
    assert!(saved.contains("# keep"));
    assert!(saved.contains("custom = 42"));
    a.save_config(crate::app::ConfigSave::Window);
    a.set_theme_mode(ThemeMode::Light);
    assert!(
        theme::parse_config(text.borrow().as_ref().unwrap())
            .config
            .outline_open
    );
    let form = crate::view::settings::SettingsForm::from_config_with_families(&a.config, &[]);
    assert!(form.apply(&a.config).outline_open);
}

#[test]
fn outline_save_failure_keeps_view_usable_and_reports_error() {
    let mut a = app_theme(Box::new(FailSaveConfig), Rc::new(Cell::new(Some(false))));
    a.toggle_outline();
    assert!(a.ui_state.outline.open);
    assert!(a.config.outline_open);
    assert!(a.ui_state.chrome.notice.contains("磁盘只读"));
    a.toggle_outline();
    assert!(!a.ui_state.outline.open);
}
