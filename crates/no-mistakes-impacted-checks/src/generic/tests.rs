use super::{dedupe_checks, dedupe_warnings, generic_checks, merge_generic_checks};
use crate::types::{CheckCommand, CheckKind, WarningRecord};
use crate::PreparedGenericChecks;
use no_mistakes_rule_kernel::config::ci_checks::{CheckCommandDef, CheckFileArgs};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
struct TestWarning {
    r#type: String,
    message: String,
    file: String,
}

impl WarningRecord for TestWarning {
    fn warning_type(&self) -> &str {
        &self.r#type
    }

    fn file(&self) -> &str {
        &self.file
    }

    fn message(&self) -> &str {
        &self.message
    }
}

#[test]
fn generic_checks_excludes_deleted_from_append() {
    let commands = vec![
        CheckCommandDef {
            name: "eslint".into(),
            include: vec!["**/*.ts".into()],
            command: vec!["eslint".into()],
            file_args: CheckFileArgs::Append,
            ..Default::default()
        },
        CheckCommandDef {
            name: "only-deleted".into(),
            include: vec!["gone/**".into()],
            command: vec!["lint".into()],
            file_args: CheckFileArgs::Append,
            ..Default::default()
        },
        CheckCommandDef {
            name: "tsc".into(),
            include: vec!["**/*.ts".into()],
            command: vec!["tsc".into()],
            file_args: CheckFileArgs::None,
            ..Default::default()
        },
    ];
    let changed = vec!["a.ts".into(), "b.ts".into(), "gone/x.ts".into()];
    let deleted = ["a.ts".into(), "gone/x.ts".into()].into_iter().collect();
    let checks = generic_checks(&commands, &changed, &deleted, false, |_, _| Ok(false)).unwrap();
    assert_eq!(
        checks
            .iter()
            .find(|check| check.name == "eslint")
            .unwrap()
            .command,
        ["eslint", "b.ts"]
    );
    assert!(!checks.iter().any(|check| check.name == "only-deleted"));
    assert!(checks.iter().any(|check| check.name == "tsc"));
}

#[test]
fn generic_checks_normalizes_dot_slash_globs() {
    let commands = vec![CheckCommandDef {
        name: "eslint".into(),
        include: vec!["./src/**/*.ts".into()],
        command: vec!["eslint".into()],
        file_args: CheckFileArgs::Append,
        ..Default::default()
    }];
    let checks = generic_checks(
        &commands,
        &["src/foo.ts".into()],
        &BTreeSet::new(),
        false,
        |_, _| Ok(false),
    )
    .unwrap();
    assert_eq!(checks[0].command, ["eslint", "src/foo.ts"]);
}

#[test]
fn generic_checks_always_emits_for_empty_changes_and_keeps_normalized_files() {
    let commands = vec![
        CheckCommandDef {
            name: "always".into(),
            command: vec!["echo".into(), "always".into()],
            file_args: CheckFileArgs::None,
            always: true,
            ..Default::default()
        },
        CheckCommandDef {
            name: "eslint".into(),
            include: vec!["src/**/*.ts".into()],
            command: vec!["eslint".into()],
            file_args: CheckFileArgs::Append,
            ..Default::default()
        },
    ];
    let changed = vec!["src/a.ts".into(), "src/b.ts".into()];
    let checks = generic_checks(&commands, &changed, &BTreeSet::new(), false, |_, _| {
        Ok(false)
    })
    .unwrap();
    assert_eq!(checks.len(), 2);
    assert_eq!(checks[0].files, changed);
    let skipped = generic_checks(&commands, &changed, &BTreeSet::new(), true, |_, _| {
        Ok(false)
    })
    .unwrap();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].name, "eslint");
    let empty = generic_checks(&commands, &[], &BTreeSet::new(), false, |_, _| Ok(false)).unwrap();
    assert_eq!(empty.len(), 1);
    assert!(empty[0].files.is_empty());
    let empty_skipped =
        generic_checks(&commands, &[], &BTreeSet::new(), true, |_, _| Ok(false)).unwrap();
    assert!(empty_skipped.is_empty());
}

#[test]
fn generic_checks_consults_entrypoint_callback_when_not_directly_included() {
    let commands = vec![CheckCommandDef {
        name: "shard-a".into(),
        entrypoints: vec!["scripts/explain/shard-a.mts".into()],
        command: vec!["node".into(), "scripts/explain/run.mts".into()],
        file_args: CheckFileArgs::None,
        ..Default::default()
    }];
    let without_graph = generic_checks(
        &commands,
        &[
            "src/billing.mts".into(),
            "scripts/explain/shard-a.mts".into(),
        ],
        &BTreeSet::new(),
        false,
        |file, set| Ok(set.is_match(file)),
    )
    .unwrap();
    assert_eq!(without_graph.len(), 1);
    assert_eq!(without_graph[0].files, ["scripts/explain/shard-a.mts"]);
}

#[test]
fn merge_generic_checks_applies_supersedes_and_preserves_covered_files() {
    let commands = vec![
        CheckCommandDef {
            name: "narrow".into(),
            command: vec!["cargo".into(), "test".into(), "-p".into(), "narrow".into()],
            file_args: CheckFileArgs::None,
            ..Default::default()
        },
        CheckCommandDef {
            name: "wide".into(),
            command: vec!["cargo".into(), "test".into(), "--workspace".into()],
            file_args: CheckFileArgs::None,
            supersedes: vec!["narrow".into()],
            ..Default::default()
        },
    ];
    let generic = vec![
        CheckCommand {
            cwd: None,
            name: "narrow".into(),
            kind: CheckKind::Generic,
            command: commands[0].command.clone(),
            files: vec!["a.rs".into()],
        },
        CheckCommand {
            cwd: None,
            name: "wide".into(),
            kind: CheckKind::Generic,
            command: commands[1].command.clone(),
            files: vec!["Cargo.toml".into()],
        },
    ];
    let merged = merge_generic_checks(&commands, Vec::new(), generic);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].name, "wide");
    assert_eq!(merged[0].files, ["Cargo.toml", "a.rs"]);
}

#[test]
fn dedupe_checks_merges_files_for_same_command() {
    let mk = |files: &[&str]| CheckCommand {
        cwd: None,
        name: "tsc".to_string(),
        kind: CheckKind::Generic,
        command: vec!["tsc".to_string()],
        files: files.iter().map(|f| f.to_string()).collect(),
    };
    let out = dedupe_checks(vec![mk(&["b.ts"]), mk(&["a.ts"])]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].files, vec!["a.ts".to_string(), "b.ts".to_string()]);
}

#[test]
fn dedupe_warnings_collapses_and_sorts() {
    let warn = |file: &str| TestWarning {
        r#type: "dynamic-import".to_string(),
        message: "x".to_string(),
        file: file.to_string(),
    };
    let deduped = dedupe_warnings(vec![warn("b.ts"), warn("a.ts"), warn("b.ts")]);
    assert_eq!(deduped.len(), 2);
    assert_eq!(deduped[0].file, "a.ts");
}

#[test]
fn prepared_generic_checks_matches_generic_checks_and_supersedes() {
    let commands = vec![
        CheckCommandDef {
            name: "always".into(),
            command: vec!["always".into()],
            file_args: CheckFileArgs::None,
            always: true,
            ..Default::default()
        },
        CheckCommandDef {
            name: "eslint".into(),
            include: vec!["src/**/*.ts".into()],
            command: vec!["eslint".into()],
            file_args: CheckFileArgs::Append,
            ..Default::default()
        },
        CheckCommandDef {
            name: "narrow".into(),
            include: vec!["crates/**".into()],
            command: vec!["cargo".into(), "-p".into(), "narrow".into()],
            file_args: CheckFileArgs::None,
            ..Default::default()
        },
        CheckCommandDef {
            name: "wide".into(),
            include: vec!["Cargo.toml".into()],
            entrypoints: vec!["entry.ts".into()],
            command: vec!["cargo".into(), "--workspace".into()],
            file_args: CheckFileArgs::None,
            supersedes: vec!["narrow".into()],
            ..Default::default()
        },
    ];
    let prepared = PreparedGenericChecks::new(&commands).unwrap();
    let changed = vec![
        "Cargo.toml".into(),
        "crates/a.rs".into(),
        "entry.ts".into(),
        "src/live.ts".into(),
        "src/deleted.ts".into(),
    ];
    let missing = BTreeSet::from(["src/deleted.ts".to_string()]);
    for skip_always in [false, true] {
        let expected = merge_generic_checks(
            &commands,
            Vec::new(),
            generic_checks(&commands, &changed, &missing, skip_always, |f, s| {
                Ok(s.is_match(f))
            })
            .unwrap(),
        );
        let actual = prepared
            .evaluate_files(&changed, &missing, skip_always, |f, s| Ok(s.is_match(f)))
            .unwrap();
        assert_eq!(actual, expected);
    }
}
