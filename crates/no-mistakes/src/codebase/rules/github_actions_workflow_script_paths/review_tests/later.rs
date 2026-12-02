use super::super::scripts::{ScriptHitKind, WorkingDir};
use super::scan_script;
use super::{dirs, invocation};

#[test]
fn absolute_interpreter_keeps_the_script_argument() {
    let hits = scan_script(
        "/usr/bin/python3 scripts/check.py\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(hits.iter().any(invocation("scripts/check.py")), "{hits:?}");
    let inline = scan_script(
        "/usr/bin/python3 -c 'print(1)'\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(inline.is_empty(), "{inline:?}");
}

#[test]
fn package_runner_directory_flag_is_unanalyzable() {
    let hits = scan_script(
        "pnpm --dir scripts exec node check.mjs\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        hits.iter().any(|hit| {
            matches!(&hit.kind, ScriptHitKind::Unanalyzable { token, .. } if token == "--dir")
        }),
        "{hits:?}"
    );
    assert!(
        hits.iter().all(|hit| !invocation("check.mjs")(hit)),
        "{hits:?}"
    );
}

#[test]
fn mid_segment_expansion_can_still_name_a_script_dir() {
    let hits = scan_script(
        "node \"scr${PART}ipts/check.sh\"\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        hits.iter()
            .any(|hit| matches!(hit.kind, ScriptHitKind::Unanalyzable { .. })),
        "{hits:?}"
    );
    let prefixed = scan_script(
        "node \"other/${FILE}.sh\"\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        prefixed
            .iter()
            .any(|hit| matches!(hit.kind, ScriptHitKind::Unanalyzable { .. })),
        "{prefixed:?}"
    );
}

#[test]
fn shell_nesting_past_four_levels_is_unanalyzable() {
    let shallow = scan_script(
        "echo \"$(echo \"$(echo \"$(./scripts/check.sh)\" )\" )\"\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        shallow.iter().any(invocation("scripts/check.sh")),
        "{shallow:?}"
    );
    let deep = scan_script(
        "echo \"$(echo \"$(echo \"$(echo \"$(echo \"$(./scripts/check.sh)\" )\" )\" )\" )\"\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        deep.iter().any(|hit| {
            matches!(&hit.kind, ScriptHitKind::Unanalyzable { detail, .. } if detail.contains("4 levels"))
        }),
        "{deep:?}"
    );
    assert!(
        deep.iter().all(|hit| !invocation("scripts/check.sh")(hit)),
        "{deep:?}"
    );
}

#[test]
fn composite_depth_limit_stays_unanalyzable_without_blocking_a_shallower_path() {
    use crate::config::v2::{
        schema::{RuleDef, RuleScope},
        NoMistakesConfig,
    };
    use std::path::PathBuf;

    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-workflow-script-paths/depth-limit"),
    );
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: super::super::RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("scriptDirs: [scripts]\nunanalyzable: report\n").unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let findings = super::super::check(&root, &config).unwrap();
    let depth_diagnostics: Vec<_> = findings
        .iter()
        .filter(|f| f.message.contains("more than 4 levels"))
        .collect();
    assert_eq!(depth_diagnostics.len(), 1, "{findings:?}");
    assert!(depth_diagnostics[0]
        .message
        .contains("only-deep/action.yml"));

    assert!(
        findings
            .iter()
            .any(|f| f.message.contains("scripts/leaf.sh")),
        "{findings:?}"
    );
}

#[test]
fn local_reusable_workflows_and_outside_repo_actions_are_unanalyzable() {
    use crate::config::v2::{
        schema::{RuleDef, RuleScope},
        NoMistakesConfig,
    };
    let root = crate::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-workflow-script-paths/edge-cases"),
    );
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: super::super::RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(
                "scriptDirs: [scripts]\ninclude: ['.github/workflows/edge.yml']\nunanalyzable: report\n",
            )
            .unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let findings = super::super::check(&root, &config).unwrap();
    let find = |needle: &str| findings.iter().find(|f| f.message.contains(needle));
    let reusable = find("local reusable workflow `./.github/workflows/other.yml`");
    assert_eq!(reusable.map(|f| f.line), Some(17), "{findings:?}");
    let outside = find("uses local action `./../outside-action`");
    assert_eq!(outside.map(|f| f.line), Some(36), "{findings:?}");
    let python = find("runs with shell `python`, which this check cannot parse");
    assert!(python.is_some(), "{findings:?}");
}

#[test]
fn reusable_job_line_handles_quotes_comments_siblings_and_misses() {
    use super::super::reusable::job_uses_line;
    let quoted = "jobs:\n\n  # note\n  'a':\n    runs-on: x\n  \"b\":\n    uses: ./w.yml\n";
    assert_eq!(job_uses_line(quoted, "b"), 7);
    let sibling = "jobs:\n  a:\n    runs-on: x\n  b:\n    uses: ./w.yml\n";
    assert_eq!(job_uses_line(sibling, "a"), 1);
    assert_eq!(job_uses_line(sibling, "missing"), 1);
    assert_eq!(job_uses_line("name: x\n", "a"), 1);
}

#[test]
fn reusable_job_line_ignores_env_keys_and_other_jobs() {
    let source = "env:\n  build: 1\njobs:\n  setup:\n    steps:\n      - uses: actions/checkout@v4\n  build:\n    uses: ./workflows/b.yml\n";
    assert_eq!(super::super::reusable::job_uses_line(source, "build"), 8);
}

#[test]
fn ruby_octal_clusters_and_bash_option_boundaries_cover_edges() {
    let hits = scan_script(
        "ruby -w00I lib scripts/build.rb\nruby -1I scripts/raw.rb\nruby --I scripts/dash.rb\nbash --init-file /dev/null -O lastpipe -c ': | cd scripts; ./init.sh'\nbash - scripts/ignored.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(hits.iter().any(invocation("scripts/build.rb")), "{hits:?}");
    assert!(hits.iter().any(invocation("scripts/raw.rb")), "{hits:?}");
    assert!(hits.iter().any(invocation("scripts/dash.rb")), "{hits:?}");
    assert!(hits.iter().any(invocation("scripts/init.sh")), "{hits:?}");
    let unclosed = super::super::scripts::scan_run(
        "bash scripts/unclosed.sh\n",
        Some("bash \"-e {0}"),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        unclosed.iter().any(invocation("scripts/unclosed.sh")),
        "{unclosed:?}"
    );
    let win_nested = super::super::scripts::scan_run(
        ": | cd scripts\n./win.sh\n",
        Some(r#"C:\msys64\usr\bin\bash --rcfile "a'b" -O lastpipe {0}"#),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        win_nested.iter().any(invocation("scripts/win.sh")),
        "{win_nested:?}"
    );
    let empty_rcfile = super::super::scripts::scan_run(
        ": | cd scripts\n./empty-rc.sh\n",
        Some("bash --rcfile \"\" -O lastpipe {0}"),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        empty_rcfile.iter().any(invocation("scripts/empty-rc.sh")),
        "{empty_rcfile:?}"
    );
}
