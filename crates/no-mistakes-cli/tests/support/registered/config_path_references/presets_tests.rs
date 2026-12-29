use crate::config;
use crate::registration::quality::package_config::config_path_references::presets::no_mistakes;
use no_mistakes_rule_kernel::validate_options::ConfigPath;

#[test]
fn recorded_provenance_still_reports_root_schema_paths() {
    let mut cfg: config::v2::NoMistakesConfig = serde_yaml::from_str(
        r#"
projects:
  app:
    root: missing-project
tests:
  playwright:
    configs: missing-playwright.config.ts
"#,
    )
    .unwrap();
    cfg.config_provenance.insert(
        ConfigPath::default().key("projects"),
        std::path::PathBuf::from(".no-mistakes.yml"),
        ConfigPath::default(),
    );
    let values: Vec<_> = no_mistakes::extract(&cfg, std::path::Path::new(".no-mistakes.yml"))
        .into_iter()
        .map(|item| item.value)
        .collect();
    assert_eq!(
        values,
        vec![
            "missing-project".to_string(),
            "missing-playwright.config.ts".to_string()
        ]
    );
    assert!(
        no_mistakes::extract(&cfg, std::path::Path::new(".no-mistakes/rules/base.yml")).is_empty()
    );
}

#[test]
fn recorded_field_origin_reports_only_the_file_that_declared_it() {
    let mut cfg = config::v2::NoMistakesConfig::default();
    let origin = ConfigPath::default().key("projects");
    let source = std::path::Path::new(".no-mistakes.yml");
    cfg.config_provenance
        .insert(origin.clone(), source.to_path_buf(), ConfigPath::default());
    assert!(no_mistakes::reports_reference(Some(&origin), &cfg, source));
    assert!(!no_mistakes::reports_reference(
        Some(&origin),
        &cfg,
        std::path::Path::new("other.yml")
    ));
    let unrecorded = ConfigPath::default().key("tests");
    assert!(!no_mistakes::reports_reference(
        Some(&unrecorded),
        &cfg,
        source
    ));
}
