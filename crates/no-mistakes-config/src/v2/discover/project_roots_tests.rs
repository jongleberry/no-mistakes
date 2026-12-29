use super::project_roots::validate;
use super::{
    declared_config_from_visible, load_v2_config_with, parse_sources_quiet, ConfigDocument,
};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

fn load_v2_config(root: &Path, cli: Option<&Path>) -> anyhow::Result<crate::v2::NoMistakesConfig> {
    load_v2_config_with(root, cli, |dir| {
        vec![dir.join(".no-mistakes/projects/apps.yml")]
    })
}

fn declared_config(root: &Path, cli: Option<&Path>) -> anyhow::Result<serde_json::Value> {
    declared_config_from_visible(root, cli, &[], |path| Ok(std::fs::read_to_string(path)?))
}

const EXPECTED: &str = "is not an existing folder. A project root is one folder, not a glob; add one project for each folder";

#[test]
fn a_glob_project_root_is_an_error() {
    let root = fixture("config/glob-project-roots");
    for (config, folder) in [
        ("star.yml", "apps/*"),
        ("braces.yml", "apps/{a,b}"),
        ("question.yml", "apps/?"),
        ("class.yml", "apps/[ab]"),
    ] {
        let path = Path::new(config);
        let expected = format!("{config}:4: projects.apps.root: `{folder}` {EXPECTED}");
        for error in [
            load_v2_config(&root, Some(path)).unwrap_err(),
            declared_config(&root, Some(path)).unwrap_err(),
        ] {
            assert!(error.to_string().ends_with(&expected), "{error}");
        }
    }
}

#[test]
fn an_existing_folder_or_a_plain_missing_root_is_valid() {
    let root = fixture("config/glob-project-roots");
    for config in [
        "existing-brackets.yml",
        "existing-braces.yml",
        "missing-plain.yml",
    ] {
        let path = Path::new(config);
        load_v2_config(&root, Some(path)).unwrap();
        declared_config(&root, Some(path)).unwrap();
    }
}

#[test]
fn a_glob_project_root_in_a_fragment_names_that_file() {
    let error = load_v2_config(&fixture("config-fragments/glob-project-root"), None)
        .unwrap_err()
        .to_string();
    let expected = format!("projects/apps.yml:4: projects.apps.root: `apps/*` {EXPECTED}");
    assert!(error.ends_with(&expected), "{error}");
}

#[test]
fn an_older_revision_may_name_a_glob_root() {
    // The commit that replaces a glob root is compared with the one that has it.
    let root = fixture("config/glob-project-roots");
    let path = root.join("star.yml");
    let source = std::fs::read_to_string(&path).unwrap();
    let documents = [ConfigDocument::primary(&path, source)];
    let config = parse_sources_quiet(&root, &documents).unwrap();
    assert_eq!(config.projects["apps"].root.as_deref(), Some("apps/*"));
    // As the active config, the same document is refused.
    validate(&root, &config, &documents).unwrap_err();
}
