use super::command_scripts;
use crate::{no_poll_wait_job, vitest_project_selection as vitest};

#[test]
fn matrix_command_variants_leave_other_script_readers_unchanged() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-run-command-policy/fixture/shared-readers.yml"
    ));
    let value = serde_yaml::from_str(source).unwrap();
    assert_eq!(command_scripts(false, &value).count(), 0);
    let path = ".github/workflows/widgets.yml";
    let polls = vec![vec!["gh".into(), "run".into(), "view".into()]];
    let loops = no_poll_wait_job::check_parsed(path, source, &value, false, &polls, false);
    assert_eq!(loops.len(), 1, "{loops:?}");
    let policy = vitest::options::compile(&vitest::Options {
        projects: vec![vitest::ProjectOption {
            project: "widgets".into(),
            workflows: vec![path.into()],
            name_filters: None,
        }],
    })
    .unwrap();
    let hits = vitest::check_parsed(path, source, &value, false, &policy);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].target.as_deref(), Some("src/widgets.test.ts"));
}

#[test]
fn matrix_command_variants_keep_computed_ports_uncertain_without_workspace_checks() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-run-command-policy/fixture/matrix/.github/workflows/list.yml"
    ));
    let value = serde_yaml::from_str(source).unwrap();
    let (hits, unknown) = crate::docker_host_ports::check_parsed_with_workspace(
        ".github/workflows/list.yml",
        source,
        &value,
        false,
        false,
    );
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert!(hits[0].message.contains("9000:80"));
    assert_eq!(unknown.len(), 1, "{unknown:?}");
    assert_eq!(unknown[0].target.as_deref(), Some("computed"));
}

#[test]
fn matrix_command_variants_keep_literals_and_uncertainty_in_mixed_lists() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-run-command-policy/fixture/mixed-commands.yml"
    ));
    let value = serde_yaml::from_str(source).unwrap();
    let (hits, unknown) = crate::docker_host_ports::check_parsed_with_workspace(
        ".github/workflows/mixed.yml",
        source,
        &value,
        false,
        true,
    );
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert!(hits[0]
        .message
        .contains("matrix.command=\"docker run -p 3000:80 app\""));
    assert_eq!(unknown.len(), 1, "{unknown:?}");
    assert_eq!(unknown[0].target.as_deref(), Some("mixed"));
}
