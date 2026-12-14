use super::*;
use std::path::{Path, PathBuf};

#[test]
fn local_use_paths_map_the_repository_root_and_reject_parents() {
    assert_eq!(local_use_relative("actions/checkout@v4"), None);
    assert_eq!(local_use_relative("./"), Some(String::new()));
    assert_eq!(local_use_relative("./."), Some(String::new()));
    assert_eq!(local_use_relative("././"), Some(String::new()));
    assert_eq!(local_use_relative("./../secret/action.yml"), None);
    assert_eq!(local_use_relative("./foo/../../secret/action.yml"), None);
    // `..actions` is a directory name, not a parent segment.
    assert_eq!(
        local_use_relative("./..actions/deploy"),
        Some("..actions/deploy".to_owned())
    );
    assert_eq!(
        local_use_relative(r".\actions\outer"),
        Some("actions/outer".to_owned())
    );
    // `.` and empty segments collapse. In-repo `..` resolves to the same descriptor.
    assert_eq!(
        local_use_relative("./.github/actions/./deploy"),
        Some(".github/actions/deploy".to_owned())
    );
    assert_eq!(
        local_use_relative("./.github/actions//deploy"),
        Some(".github/actions/deploy".to_owned())
    );
    assert_eq!(
        local_use_relative("./.github/actions/deploy/../deploy"),
        Some(".github/actions/deploy".to_owned())
    );
}

#[test]
fn descriptor_index_ignores_paths_without_file_names() {
    assert!(action_descriptors(Path::new("/repo"), [PathBuf::from("/")]).is_empty());
}

#[test]
fn tagged_and_non_string_uses_do_not_invent_local_actions() {
    use serde_yaml::value::{Tag, TaggedValue};

    let mut mapping = serde_yaml::Mapping::new();
    mapping.insert(
        Value::String("uses".into()),
        Value::String("  ./actions/outer  ".into()),
    );
    let tagged = Value::Tagged(Box::new(TaggedValue {
        tag: Tag::new("!relative"),
        value: Value::Mapping(mapping),
    }));
    let mut uses = Vec::new();
    collect_local_uses(&tagged, &mut uses);
    assert_eq!(uses, vec!["./actions/outer".to_owned()]);

    let mut ignored = serde_yaml::Mapping::new();
    ignored.insert(Value::String("uses".into()), Value::Sequence(Vec::new()));
    uses.clear();
    collect_local_uses(&Value::Mapping(ignored), &mut uses);
    assert!(uses.is_empty());
}

#[test]
fn descriptors_follow_directories_and_ignore_workflow_files() {
    assert_eq!(descriptor_relatives(""), ["action.yml", "action.yaml"]);
    assert_eq!(descriptor_relatives("."), ["action.yml", "action.yaml"]);
    assert_eq!(
        descriptor_relatives("actions/outer"),
        ["actions/outer/action.yml", "actions/outer/action.yaml"]
    );
    assert_eq!(
        descriptor_relatives("actions/outer/action.yml"),
        ["actions/outer/action.yml"]
    );
    assert_eq!(descriptor_relatives("action.yaml"), ["action.yaml"]);
    assert!(descriptor_relatives(".github/workflows/reusable.yml").is_empty());
    assert!(descriptor_relatives(".github/workflows/reusable.yaml").is_empty());
}

#[test]
fn action_descriptors_match_portable_backslash_local_use_keys() {
    let descriptors = action_descriptors(
        Path::new("/repo"),
        [PathBuf::from(r"/repo/actions/a\b/action.yml")],
    );
    let key = &descriptor_relatives(&local_use_relative(r"./actions/a\b").unwrap())[0];
    assert_eq!(key, "actions/a/b/action.yml");
    assert_eq!(
        descriptors.get(key),
        Some(&PathBuf::from(r"/repo/actions/a\b/action.yml"))
    );
}

#[test]
fn referenced_local_action_paths_follows_workflow_and_action_uses_from_fixture() {
    use crate::ci_workflows::WorkflowSnapshot;

    let root = no_mistakes_rule_kernel::paths::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ci-prepared-secret-inventory"),
    );
    let workflows = crate::test_support::parsed_workflows(
        &root,
        &no_mistakes_rule_kernel::config::ci_checks::CiConfig::default(),
    );
    let snapshot = crate::test_support::FsWorkflowSnapshot;
    let paths = snapshot.visible_paths_for(&root);
    let selected = referenced_local_action_paths(
        &root,
        &workflows,
        paths.iter().cloned(),
        &crate::test_support::FsWorkflowYamlSource,
    );
    assert_eq!(
        selected,
        vec![
            root.join("actions/invalid/action.yaml"),
            root.join("actions/valid/action.yml"),
        ]
    );
}
