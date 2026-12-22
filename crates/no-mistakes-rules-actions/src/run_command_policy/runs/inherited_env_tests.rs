use super::*;
use tests::*;

#[test]
fn require_env_accepts_step_job_workflow_and_leading_assignment_scopes() {
    let plain = env_workflow("", "tool run");
    assert_eq!(env_check(&plain), (2, 0));
    let workflow = env_workflow(
        "env:\n  API_TOKEN: token\n  DEPLOY_TARGET: prod\n",
        "tool run",
    );
    assert_eq!(env_check(&workflow), (0, 0));
    let job = plain.replace(
        "  build:\n",
        "  build:\n    env:\n      API_TOKEN: token\n      DEPLOY_TARGET: prod\n",
    );
    assert_eq!(env_check(&job), (0, 0));
    let step = plain.replace(
        "      - run: |",
        "      - env:\n          API_TOKEN: token\n          DEPLOY_TARGET: prod\n        run: |",
    );
    assert_eq!(env_check(&step), (0, 0));
    let assigned = env_workflow("", "API_TOKEN=x DEPLOY_TARGET=prod tool run");
    assert_eq!(env_check(&assigned), (0, 0));
}

#[test]
fn require_env_uses_unknown_path_for_merge_shell_files_and_nested_commands() {
    let merged = env_workflow("env:\n  <<: base\n", "tool run");
    let (findings, _) = env_check(&merged);
    assert_eq!(findings, 1);
    let nested = env_workflow("", "bash -c 'tool run'");
    assert_eq!(env_check(&nested), (2, 0));
    let inherited = env_workflow(
        "env:\n  API_TOKEN: token\n  DEPLOY_TARGET: prod\n",
        "bash -c 'tool run'",
    );
    assert_eq!(env_check(&inherited), (0, 0));
    let outer = env_workflow("", "API_TOKEN=x DEPLOY_TARGET=prod bash -c 'tool run'");
    assert_eq!(env_check(&outer), (0, 0));

    let shell = check_shell_source(
        "scripts/deploy.sh",
        "tool run\n",
        &env_policy(),
        Unanalyzable::Report,
        None,
    );
    assert_eq!(shell.findings.len(), 1);
    assert!(shell.findings[0].message.contains("unknown caller"));
    assert_eq!(shell.findings[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn require_env_shell_mutation_commands_do_not_prove_presence_or_absence() {
    let exported = env_workflow(
        "",
        "export API_TOKEN=x DEPLOY_TARGET=prod\n          tool run",
    );
    let out = check_parsed(
        ".github/workflows/env.yml",
        &exported,
        false,
        &serde_yaml::from_str(&exported).unwrap(),
        &env_policy(),
        Unanalyzable::Report,
        None,
    );
    assert_eq!(out.findings.len(), 1, "{:?}", out.findings);
    assert_eq!(out.findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(out.findings[0].message.contains("cannot be proven"));

    let unset = env_workflow(
        "env:\n  API_TOKEN: token\n  DEPLOY_TARGET: prod\n",
        "unset API_TOKEN\n          tool run",
    );
    let out = check_parsed(
        ".github/workflows/env.yml",
        &unset,
        false,
        &serde_yaml::from_str(&unset).unwrap(),
        &env_policy(),
        Unanalyzable::Report,
        None,
    );
    assert_eq!(out.findings.len(), 1, "{:?}", out.findings);
    assert_eq!(out.findings[0].target.as_deref(), Some("unanalyzable"));
    let sourced = env_workflow("", "source scripts/env.sh\n          tool run");
    let out = check_parsed(
        ".github/workflows/env.yml",
        &sourced,
        false,
        &serde_yaml::from_str(&sourced).unwrap(),
        &env_policy(),
        Unanalyzable::Report,
        None,
    );
    assert_eq!(out.findings.len(), 1, "{:?}", out.findings);
    assert_eq!(out.findings[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn require_env_command_substitutions_inherit_prior_shell_uncertainty() {
    let source = env_workflow("", "source scripts/env.sh\n          OUT=$(tool run)");
    let out = check_parsed(
        ".github/workflows/env.yml",
        &source,
        false,
        &serde_yaml::from_str(&source).unwrap(),
        &env_policy(),
        Unanalyzable::Report,
        None,
    );
    assert_eq!(out.findings.len(), 1, "{:?}", out.findings);
    assert_eq!(out.findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(out.findings[0].message.contains("cannot be proven"));
}

#[test]
fn require_env_accounts_for_wrapper_environment_reset() {
    let scopes = "env:\n  API_TOKEN: token\n  DEPLOY_TARGET: prod\n";
    let cleared = env_workflow(scopes, "env -i tool run");
    let (findings, _) = env_check(&cleared);
    assert_eq!(findings, 1);

    let sudo = env_workflow(scopes, "sudo tool run");
    let value = serde_yaml::from_str(&sudo).unwrap();
    let out = check_parsed(
        ".github/workflows/env.yml",
        &sudo,
        false,
        &value,
        &env_policy(),
        Unanalyzable::Report,
        None,
    );
    assert_eq!(out.findings.len(), 1, "{:?}", out.findings);
    assert_eq!(out.findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(out.findings[0].message.contains("wrapper may reset"));

    let preserved = env_workflow(scopes, "sudo -E tool run");
    assert_eq!(env_check(&preserved), (0, 0));
    let partial = env_workflow(scopes, "sudo --preserve-env=API_TOKEN tool run");
    let (findings, _) = env_check(&partial);
    assert_eq!(findings, 1);

    let nested_cleared = env_workflow(scopes, "env -i bash -c 'tool run'");
    let (findings, _) = env_check(&nested_cleared);
    assert_eq!(findings, 1);
    let nested_sudo = env_workflow(scopes, "sudo bash -c 'tool run'");
    let (findings, _) = env_check(&nested_sudo);
    assert_eq!(findings, 1);
}

#[test]
fn require_env_command_substitution_stays_definite_before_a_later_mutation() {
    let source = env_workflow(
        "",
        "OUT=$(tool run)
          export API_TOKEN=later",
    );
    let out = check_parsed(
        ".github/workflows/env.yml",
        &source,
        false,
        &serde_yaml::from_str(&source).unwrap(),
        &env_policy(),
        Unanalyzable::Report,
        None,
    );
    assert_eq!(out.findings.len(), 2, "{:?}", out.findings);
    assert!(out
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() != Some("unanalyzable")));
}

#[test]
fn require_env_is_unproven_after_a_step_that_can_export() {
    for earlier in [
        "run: echo \"API_TOKEN=x\" >> \"$GITHUB_ENV\"",
        "uses: vendor/export-vars@v1",
    ] {
        let source = format!(
            "on: push\njobs:\n  build:\n    steps:\n      - {earlier}\n      - run: tool run\n"
        );
        let value = serde_yaml::from_str(&source).unwrap();
        let out = check_parsed(
            ".github/workflows/w.yml",
            &source,
            false,
            &value,
            &env_policy(),
            Unanalyzable::Report,
            None,
        );
        assert!(
            out.findings
                .iter()
                .all(|finding| finding.target.as_deref() == Some("unanalyzable")),
            "{earlier}: {:?}",
            out.findings
        );
        assert_eq!(out.findings.len(), 1, "{earlier}: {:?}", out.findings);
    }
}
