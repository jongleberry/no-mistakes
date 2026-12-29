use super::validate_supersedes;
use crate::v2::schema::{CheckCommandDef, CheckFileArgs};

fn check(name: &str, covers: &[&str]) -> CheckCommandDef {
    CheckCommandDef {
        name: name.into(),
        supersedes: covers.iter().map(|name| (*name).into()).collect(),
        file_args: CheckFileArgs::None,
        ..Default::default()
    }
}

#[test]
fn supersedes_allows_independent_whole_project_checks() {
    assert!(validate_supersedes(&[check("broad", &["small"]), check("small", &[])]).is_ok());
}

#[test]
fn supersedes_rejects_missing_ambiguous_or_chained_targets() {
    for invalid in [
        vec![check("broad", &["missing"])],
        vec![check("broad", &["broad"])],
        vec![
            check("broad", &["small"]),
            check("small", &[]),
            check("small", &[]),
        ],
        vec![
            check("broad", &["small"]),
            check("small", &["tiny"]),
            check("tiny", &[]),
        ],
        vec![
            check("broad", &["small"]),
            check("broad", &[]),
            check("small", &[]),
        ],
        vec![check("", &["small"]), check("small", &[])],
        vec![check("broad", &[""]), check("", &[])],
    ] {
        assert!(validate_supersedes(&invalid).is_err(), "{invalid:?}");
    }
}

#[test]
fn duplicate_supersession_names_both_entries_and_the_fix() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/duplicate-supersession");
    let error = crate::v2::load_v2_config_with(&root, None, |dir| {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(current) = stack.pop() {
            if let Ok(entries) = std::fs::read_dir(&current) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        stack.push(path);
                    } else {
                        out.push(path);
                    }
                }
            }
        }
        out.sort();
        out
    })
    .unwrap_err();
    let details = format!("{error:#}");
    for expected in [
        "(broad)",
        "(other)",
        "both reference small",
        "Remove one reference.",
    ] {
        assert!(details.contains(expected), "{details}");
    }
}

#[test]
fn supersedes_rejects_file_arguments_at_either_end() {
    for index in 0..2 {
        let mut invalid = [check("broad", &["small"]), check("small", &[])];
        invalid[index].file_args = CheckFileArgs::Append;
        assert!(validate_supersedes(&invalid).is_err(), "{invalid:?}");
    }
}

#[test]
fn entrypoints_parse_and_validate_with_always_and_globs() {
    let valid = crate::v2::discover::parse_v2_config_quiet(
        std::path::Path::new("."),
        "checks:\n  commands:\n    - name: shard\n      entrypoints: [\"scripts/shard-*.mts\"]\n      command: [node, scripts/run.mts]\n      fileArgs: none\n",
        std::path::Path::new("valid.yml"),
    )
    .unwrap();
    assert_eq!(
        valid.checks.commands[0].entrypoints,
        vec!["scripts/shard-*.mts".to_string()]
    );

    let invalid_always = crate::v2::discover::parse_v2_config_quiet(
        std::path::Path::new("."),
        "checks:\n  commands:\n    - name: invalid\n      always: true\n      entrypoints: [\"scripts/shard.mts\"]\n      command: [echo, always]\n      fileArgs: none\n",
        std::path::Path::new("invalid.yml"),
    )
    .unwrap_err();
    assert!(invalid_always.to_string().contains(
        "checks.commands[0].always runs once for the whole project, so file selection is invalid; remove entrypoints"
    ));

    let invalid_glob = crate::v2::discover::parse_v2_config_quiet(
        std::path::Path::new("."),
        "checks:\n  commands:\n    - name: invalid\n      entrypoints: [\"[\"]\n      command: [echo, invalid]\n      fileArgs: none\n",
        std::path::Path::new("invalid.yml"),
    )
    .unwrap_err();
    assert!(invalid_glob
        .to_string()
        .contains("checks.commands[0].entrypoints[0]"));
}

#[test]
fn task_inputs_validate_turbo_nx_and_always_constraints() {
    let valid = crate::v2::discover::parse_v2_config_quiet(
        std::path::Path::new("."),
        "checks:\n  commands:\n    - name: web-lint\n      taskInputs:\n        - turbo:\n            task: lint\n            projectRoot: apps/web\n        - nx:\n            project: apps/web/project.json\n            target: lint\n      command: [pnpm, lint]\n      fileArgs: none\n",
        std::path::Path::new("valid.yml"),
    )
    .unwrap();
    assert_eq!(valid.checks.commands[0].task_inputs.len(), 2);

    let invalid_always = crate::v2::discover::parse_v2_config_quiet(
        std::path::Path::new("."),
        "checks:\n  commands:\n    - name: invalid\n      always: true\n      taskInputs:\n        - turbo:\n            task: lint\n      command: [echo, always]\n      fileArgs: none\n",
        std::path::Path::new("invalid.yml"),
    )
    .unwrap_err();
    assert!(invalid_always.to_string().contains("remove taskInputs"));

    let both_set = crate::v2::discover::parse_v2_config_quiet(
        std::path::Path::new("."),
        "checks:\n  commands:\n    - name: invalid\n      taskInputs:\n        - turbo:\n            task: lint\n          nx:\n            target: lint\n      command: [echo, both]\n      fileArgs: none\n",
        std::path::Path::new("invalid.yml"),
    )
    .unwrap_err();
    assert!(both_set
        .to_string()
        .contains("must specify either turbo or nx, not both"));

    let blank_task = crate::v2::discover::parse_v2_config_quiet(
        std::path::Path::new("."),
        "checks:\n  commands:\n    - name: invalid\n      taskInputs:\n        - turbo:\n            task: \" \"\n      command: [echo, blank]\n      fileArgs: none\n",
        std::path::Path::new("invalid.yml"),
    )
    .unwrap_err();
    assert!(blank_task
        .to_string()
        .contains("checks.commands[0].taskInputs[0].turbo.task must not be blank"));
}
