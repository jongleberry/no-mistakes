use super::*;
use crate::run_command_policy::judge::{EnvState, Hit, HitKind};
use crate::run_command_policy::options::tests::compile_yaml;
use crate::run_command_policy::runs::check_parsed;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

fn scan_with(yaml: &str, script: &str, env: &EnvState) -> Vec<String> {
    let compiled = compile_yaml(yaml);
    let wrapper = compiled.require_wrapper.as_ref().expect("requireWrapper");
    let mut hits: Vec<Hit> = Vec::new();
    super::super::scan(script, &compiled, wrapper, env, &mut hits);
    hits.into_iter()
        .map(|hit| match hit.kind {
            HitKind::Unwrapped { command, .. } => command,
            other => panic!("{script}: {other:?}"),
        })
        .collect()
}

const EXCEPT_YAML: &str = r#"
requireWrapper:
  command: timeout
  except:
    - [bash, "$GITHUB_WORKSPACE/ci/bounded.sh"]
    - [bash, "${GITHUB_WORKSPACE}/ci/braced.sh"]
    - [bash, "$GITHUB_ACTION_PATH/ci/local.sh"]
    - [bash, "${GITHUB_ACTION_PATH}/ci/local-braced.sh"]
    - [bash, "$GITHUB_WORKSPACE/../escape.sh"]
    - [bash, "$CUSTOM_DIR/ci/bounded.sh"]
    - [bash, "$GITHUB_WORKSPACE/ci/$SCRIPT"]
    - [bash, "$GITHUB_WORKSPACE_EXTRA/ci/bounded.sh"]
    - [bash, "$GITHUB_WORKSPACE/ci/a.sh", literal]
"#;

#[test]
fn entry_var_accepts_only_clean_runner_variables() {
    assert_eq!(
        entry_var("$GITHUB_WORKSPACE/ci/bounded.sh"),
        Some("GITHUB_WORKSPACE")
    );
    assert_eq!(
        entry_var("${GITHUB_WORKSPACE}/ci/braced.sh"),
        Some("GITHUB_WORKSPACE")
    );
    assert_eq!(
        entry_var("$GITHUB_ACTION_PATH/ci/local.sh"),
        Some("GITHUB_ACTION_PATH")
    );
    assert_eq!(
        entry_var("${GITHUB_ACTION_PATH}"),
        Some("GITHUB_ACTION_PATH")
    );
    assert_eq!(entry_var("$GITHUB_WORKSPACE_EXTRA/a.sh"), None);
    assert_eq!(entry_var("$GITHUB_WORKSPACE/../escape.sh"), None);
    assert_eq!(entry_var("$GITHUB_WORKSPACE/ci/$SCRIPT"), None);
    assert_eq!(entry_var("$GITHUB_WORKSPACE/ci/`id`"), None);
    assert_eq!(entry_var("$GITHUB_WORKSPACE/${{ inputs.p }}"), None);
    assert_eq!(entry_var("$CUSTOM_DIR/ci/bounded.sh"), None);
}

#[test]
fn matches_exact_quoted_and_concatenated_runner_operands() {
    let env = EnvState::default();
    for (script, expected) in [
        (r#"bash "$GITHUB_WORKSPACE/ci/bounded.sh""#, &[][..]),
        (r#"bash -e "$GITHUB_WORKSPACE/ci/bounded.sh""#, &[][..]),
        (r#"bash "$GITHUB_WORKSPACE"/ci/bounded.sh"#, &[][..]),
        (r#"bash "$GITHUB_WORKSPACE"/'ci/bounded.sh'"#, &[][..]),
        (r#"bash "$GITHUB_WORKSPACE/ci/a.sh" literal"#, &[]),
        (r#"bash "$GITHUB_WORKSPACE/ci/a.sh" other"#, &["bash"]),
        (r#"bash "$GITHUB_WORKSPACE/ci/a.sh""#, &["bash"]),
        (r#"bash -- "$GITHUB_WORKSPACE/ci/bounded.sh""#, &["bash"]),
        (r#"bash "$GITHUB_WORKSPACE/ci/a.sh" "$OTHER""#, &["bash"]),
        (r#"bash "$GITHUB_WORKSPACE/ci/bounded.sh" --arg"#, &[]),
        (r#"bash "${GITHUB_WORKSPACE}/ci/braced.sh""#, &[]),
        (r#"bash "$GITHUB_ACTION_PATH/ci/local.sh""#, &[]),
        (r#"bash "${GITHUB_ACTION_PATH}/ci/local-braced.sh""#, &[]),
        (r#"bash "${GITHUB_WORKSPACE}/ci/bounded.sh""#, &["bash"]),
        (r#"bash $GITHUB_WORKSPACE/ci/bounded.sh"#, &["bash"]),
        (r#"bash "$GITHUB_WORKSPACE"/*.sh"#, &["bash"]),
        (r#"bash "$GITHUB_WORKSPACE/$(id)""#, &["bash", "id"]),
        (r#"bash "$GITHUB_WORKSPACE/${{ inputs.p }}""#, &["bash"]),
        (r#"bash "$GITHUB_WORKSPACE"/${{ inputs.p }}"#, &["bash"]),
        (r#"bash "$GITHUB_WORKSPACE"$OTHER/ci/bounded.sh"#, &["bash"]),
        (r#"bash "\$GITHUB_WORKSPACE/ci/bounded.sh""#, &["bash"]),
        (r#"bash "$GITHUB_WORKSPACE/ci/\$x""#, &["bash"]),
        (r#"bash "$GITHUB_WORKSPACE/ci/`id`""#, &["bash", "id"]),
        (r#"bash '$GITHUB_WORKSPACE/ci/bounded.sh'"#, &["bash"]),
        (r#"bash "$CUSTOM_DIR/ci/bounded.sh""#, &["bash"]),
        (r#"bash "$GITHUB_WORKSPACE/../escape.sh""#, &["bash"]),
        (r#"bash "$GITHUB_WORKSPACE_EXTRA/ci/bounded.sh""#, &["bash"]),
        (r#"other "$GITHUB_WORKSPACE/ci/bounded.sh""#, &["other"]),
    ] {
        assert_eq!(scan_with(EXCEPT_YAML, script, &env), expected, "{script}");
    }
}

#[test]
fn rejects_runner_variable_assignments_unsets_and_uncertain_wrappers() {
    let env = EnvState::default();
    for script in [
        r#"GITHUB_WORKSPACE=/x; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"export GITHUB_WORKSPACE=/x; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"for GITHUB_WORKSPACE in /x; do bash "$GITHUB_WORKSPACE/ci/bounded.sh"; done"#,
        r#"unset -v GITHUB_WORKSPACE; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#": "${GITHUB_WORKSPACE:=/x}"; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#": "${GITHUB_WORKSPACE=/x}"; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"read -rp "dir:" GITHUB_WORKSPACE; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"read -r -- GITHUB_WORKSPACE; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"mapfile -O 0 GITHUB_WORKSPACE; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"readarray -t GITHUB_WORKSPACE; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"printf -v GITHUB_WORKSPACE '%s' /x; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"printf -vGITHUB_WORKSPACE '%s' /x; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"GITHUB_WORKSPACE=/x bash -c 'bash "$GITHUB_WORKSPACE/ci/bounded.sh"'"#,
        r#"env GITHUB_WORKSPACE=/x bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"env GITHUB_WORKSPACE=/x bash -c 'bash "$GITHUB_WORKSPACE/ci/bounded.sh"'"#,
        r#"env -i bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"env -i bash -c 'bash "$GITHUB_WORKSPACE/ci/bounded.sh"'"#,
        r#"env -u GITHUB_WORKSPACE bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"env -u GITHUB_WORKSPACE bash -c 'bash "$GITHUB_WORKSPACE/ci/bounded.sh"'"#,
        r#"sudo bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
    ] {
        assert_eq!(
            scan_with(EXCEPT_YAML, script, &env),
            vec!["bash"],
            "{script}"
        );
    }
    // Unrelated env vars and non-assigning printf/expansion keep the match.
    for script in [
        r#"env OTHER=1 bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"printf '%s\n' -v GITHUB_WORKSPACE; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#"printf -- -v GITHUB_WORKSPACE; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
        r#": "${GITHUB_WORKSPACE:-/fallback}"; bash "$GITHUB_WORKSPACE/ci/bounded.sh""#,
    ] {
        assert_eq!(
            scan_with(EXCEPT_YAML, script, &env),
            Vec::<String>::new(),
            "{script}"
        );
    }
}

#[test]
fn env_mapping_unknown_blocks_runner_var_except_in_yaml() {
    let compiled = compile_yaml(EXCEPT_YAML);
    for (label, yaml, expect_findings) in [
        (
            "malformed-env",
            "on: push\njobs:\n  b:\n    env: invalid\n    steps:\n      - run: bash \"$GITHUB_WORKSPACE/ci/bounded.sh\"\n",
            1,
        ),
        (
            "merge-key-env",
            "on: push\njobs:\n  b:\n    env:\n      <<: base\n    steps:\n      - run: bash \"$GITHUB_WORKSPACE/ci/bounded.sh\"\n",
            1,
        ),
        (
            "non-string-env-key",
            "on: push\njobs:\n  b:\n    env:\n      1: a\n    steps:\n      - run: bash \"$GITHUB_WORKSPACE/ci/bounded.sh\"\n",
            1,
        ),
        (
            "after-uses-and-github-env",
            "on: push\njobs:\n  b:\n    steps:\n      - uses: actions/checkout@v4\n      - run: echo FOO=bar >> \"$GITHUB_ENV\"\n      - run: bash \"$GITHUB_WORKSPACE/ci/bounded.sh\"\n",
            0,
        ),
    ] {
        let value: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = check_parsed(
            ".github/workflows/w.yml",
            yaml,
            false,
            &value,
            &compiled,
            Unanalyzable::Report,
            None,
        );
        assert_eq!(
            out.findings.len(),
            expect_findings,
            "{label}: {:?}",
            out.findings
        );
    }
}

#[test]
fn trap_and_heredoc_inherit_assigned_runner_vars_without_satisfying_require_env() {
    let env = EnvState::default();
    for (script, expected) in [
        (
            "GITHUB_WORKSPACE=/x\ntrap 'bash \"$GITHUB_WORKSPACE/ci/bounded.sh\"' EXIT",
            &["bash"][..],
        ),
        (
            "unset GITHUB_ACTION_PATH\ntrap 'bash \"$GITHUB_ACTION_PATH/ci/local.sh\"' EXIT",
            &["bash"][..],
        ),
        ("trap 'bash \"$GITHUB_WORKSPACE/ci/bounded.sh\"' EXIT", &[]),
        (
            "GITHUB_WORKSPACE=/x\n: <<EOF\n$(bash \"$GITHUB_WORKSPACE/ci/bounded.sh\")\nEOF",
            &["bash"][..],
        ),
        (
            "unset GITHUB_ACTION_PATH\n: <<EOF\n$(bash \"$GITHUB_ACTION_PATH/ci/local.sh\")\nEOF",
            &["bash"][..],
        ),
        (
            ": <<EOF\n$(bash \"$GITHUB_WORKSPACE/ci/bounded.sh\")\nEOF",
            &[],
        ),
    ] {
        assert_eq!(scan_with(EXCEPT_YAML, script, &env), expected, "{script}");
    }

    let combined = compile_yaml(
        r#"
commands:
  - command: [tool]
    requireEnv: [GITHUB_WORKSPACE]
requireWrapper:
  command: timeout
  except:
    - [bash, "$GITHUB_WORKSPACE/ci/bounded.sh"]
"#,
    );
    let wrapper = combined.require_wrapper.as_ref().expect("requireWrapper");
    let mut hits = Vec::new();
    super::super::scan(
        "unset GITHUB_WORKSPACE\ntimeout 5 bash -c 'tool'",
        &combined,
        wrapper,
        &EnvState::default(),
        &mut hits,
    );
    assert!(
        hits.iter().any(|hit| matches!(
            &hit.kind,
            HitKind::Unanalyzable { detail, .. } if detail.contains("GITHUB_WORKSPACE")
        )),
        "expected requireEnv unanalyzable for GITHUB_WORKSPACE, got {hits:?}"
    );
}
