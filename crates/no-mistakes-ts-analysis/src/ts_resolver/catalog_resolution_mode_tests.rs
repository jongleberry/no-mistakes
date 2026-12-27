use super::*;

fn lumora(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/lumora")
            .join(name),
    )
}

#[test]
fn lumora_json_defaults_follow_resolution_and_overrides() {
    let root = lumora("defaults");
    let mut builder = CatalogBuilder::new(&root, &[], &[], None, None);
    for (name, expected) in [
        ("empty", true),
        ("esnext", true),
        ("amd", false),
        ("node16", false),
        ("node18", false),
        ("node20", true),
        ("nodenext", true),
        ("disabled", false),
        ("on", true),
        ("reset", true),
    ] {
        let config = builder
            .load_effective(&root.join(format!("{name}.json")))
            .unwrap();
        assert_eq!(config.resolves_json(), expected, "{name}");
    }
}

#[test]
fn lumora_missing_base_leaves_mode_unknown_until_overridden() {
    let root = lumora("missing");
    let mut builder = CatalogBuilder::new(&root, &[], &[], None, None);
    for (file, expected) in [
        ("explicit.json", Some("bundler")),
        ("reset.json", Some("bundler")),
        ("tsconfig.json", None),
        ("last.json", None),
        ("module.json", None),
        ("partial.json", None),
    ] {
        let path = root.join(file);
        let (_, emit) = load_tsconfig_with_emit(&path, None).unwrap();
        let effective = builder.load_effective(&path).unwrap();
        let config = CatalogConfig::automatic(path, effective, false, true);
        assert_eq!(
            (emit.resolution_mode(), config.resolution_mode()),
            (expected, expected)
        );
    }
}

#[test]
fn lumora_missing_base_preserves_the_last_readable_node_emit_setting() {
    let root = lumora("missing");
    let path = root.join("node-first.json");
    let (_, emit) = load_tsconfig_with_emit(&path, None).unwrap();
    let mut builder = CatalogBuilder::new(&root, &[], &[], None, None);
    let effective = builder.load_effective(&path).unwrap();
    let config = CatalogConfig::automatic(path, effective, false, true);
    assert!(emit.node_module_mode());
    assert_eq!(config.module.as_deref(), Some("node16"));
    assert_eq!(emit.resolution_mode(), None);
    assert_eq!(config.resolution_mode(), None);
}

#[test]
fn lumora_missing_base_conditions_separate_confirmed_and_possible() {
    let root = lumora("conditions");
    let mut builder = CatalogBuilder::new(&root, &[], &[], None, None);
    let cases = [
        ("tsconfig.json", &[][..], &[][..], &["alpha"][..]),
        ("before-missing.json", &[], &[], &["alpha"]),
        ("before-missing-bundler.json", &[], &[], &["alpha"]),
        ("before-missing-node10.json", &[], &[], &[]),
        ("before-missing-cleared.json", &[], &[], &[]),
        ("settled-bundler.json", &["alpha"], &["alpha"], &[]),
        ("settled-node10.json", &[], &[], &[]),
    ];
    for (file, expected_loaded, expected_confirmed, expected_possible) in cases {
        let path = root.join(file);
        let loaded = load_tsconfig_with_options(&path, None).unwrap();
        let effective = builder.load_effective(&path).unwrap();
        let config = CatalogConfig::automatic(path, effective, false, true);
        let loaded_conditions: Vec<&str> = loaded
            .custom_conditions
            .iter()
            .map(String::as_str)
            .collect();
        let confirmed: Vec<&str> = config
            .custom_conditions
            .iter()
            .map(String::as_str)
            .collect();
        let possible: Vec<&str> = config
            .possible_custom_conditions
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(loaded_conditions.as_slice(), expected_loaded, "{file}");
        assert_eq!(confirmed.as_slice(), expected_confirmed, "{file}");
        assert_eq!(possible.as_slice(), expected_possible, "{file}");
    }
}
