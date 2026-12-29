use super::load_v2_config_with_path_from_visible;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/config-fragments")
        .join(name)
}

#[test]
fn fragment_only_formats_and_ignored_files() {
    let root = fixture("cases");
    let visible = [
        "one.yaml",
        "two.json",
        "three.jsonc",
        "readme.md",
        ".ignored",
    ]
    .map(|name| root.join(".no-mistakes/rules").join(name));
    let (config, _) = load_v2_config_with_path_from_visible(&root, None, &visible).unwrap();
    assert!(config.rules.is_empty());
}

#[test]
fn invalid_paths_and_duplicate_scalars_name_the_sources() {
    for (name, file, expected) in [
        ("direct", ".no-mistakes/config.yml", "directly inside"),
        (
            "bad-extension",
            ".no-mistakes/rules/invalid.txt",
            "unsupported config fragment",
        ),
    ] {
        let root = fixture(name);
        let error =
            load_v2_config_with_path_from_visible(&root, None, &[root.join(file)]).unwrap_err();
        assert!(error.to_string().contains(expected));
    }
    let root = fixture("scalar");
    let paths = [
        root.join(".no-mistakes.yml"),
        root.join(".no-mistakes/projects/one.yml"),
    ];
    let error = load_v2_config_with_path_from_visible(&root, None, &paths)
        .unwrap_err()
        .to_string();
    assert!(error.contains(".no-mistakes.yml") && error.contains("projects/one.yml"));
}

#[test]
fn typed_fragment_errors_point_to_authored_file_and_line() {
    let root = fixture("invalid-type");
    let path = root.join(".no-mistakes/tests/bad.yml");
    let error = load_v2_config_with_path_from_visible(&root, None, &[path])
        .unwrap_err()
        .to_string();
    assert!(error.contains(".no-mistakes/tests/bad.yml:4"), "{error}");
}

#[test]
fn an_empty_root_config_can_be_extended_by_fragments() {
    let root = fixture("empty-root");
    let visible = [".no-mistakes.yml", ".no-mistakes/rules/empty.yml"].map(|file| root.join(file));
    let (config, _) = load_v2_config_with_path_from_visible(&root, None, &visible).unwrap();
    assert!(config.rules.is_empty());
}

#[test]
fn nested_named_lists_belong_to_their_own_appended_rule() {
    let root = fixture("nested-names");
    let paths = [
        root.join(".no-mistakes/rules/a.yml"),
        root.join(".no-mistakes/rules/b.yml"),
    ];
    let (config, _) = load_v2_config_with_path_from_visible(&root, None, &paths).unwrap();
    assert_eq!(config.rules.len(), 2);
}

#[test]
fn root_directory_documentation_is_not_a_config_fragment() {
    let root = fixture("readme");
    let visible = [root.join(".no-mistakes/README.md")];
    assert_eq!(
        super::declared_config_from_visible(&root, None, &visible, |path| {
            Ok(std::fs::read_to_string(path)?)
        })
        .unwrap(),
        serde_json::json!({})
    );
}
