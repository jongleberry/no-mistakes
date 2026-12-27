use super::*;
use tests::*;

#[test]
fn covers_default_messages_any_scope_per_pattern_message_and_yaml_shapes() {
    let compiled = compile_yaml(
        r#"
commands:
  - command: [gh, api]
    valueFlags: [-f, -f, --method]
    whenAnyArgs: [-f]
    requireAnyArgs: [--method, -X]
    message: "   "
  - command: [gh, api]
    forbidArgPatterns:
      - pattern: 'secret'
        scope: any
        message: "Do not pass secrets on the command line."
      - pattern: 'legacy'
  - command: [git, push]
    whenAnyArgs: [origin]
    requireArgs: [HEAD, [--force-with-lease, main]]
"#,
    );
    let yaml = "\u{feff}name: Shapes\non: push\njobs:\n  folded:\n    runs-on: ubuntu-latest\n    steps:\n      - run: >\n          gh api\n          -f=x=1\n          secret\n          legacy\n      - run: >\n          git push origin\n  flow:\n    runs-on: ubuntu-latest\n    steps: [{ run: 'gh api -f x=1 repos/o/r' }, { run: 'gh api \"unclosed' }, { run: 'eval x' }]\n";
    let yaml = yaml.trim_start_matches('\u{feff}');
    let value = serde_yaml::from_str(yaml).unwrap();
    let out = check_parsed(
        ".github/workflows/shapes.yml",
        yaml,
        false,
        &value,
        &compiled,
        Unanalyzable::Advise,
        None,
    );
    assert!(out
        .findings
        .iter()
        .any(|f| f.message.contains("Pass one of those arguments")));
    assert!(out.findings.iter().any(|f| f
        .message
        .contains("Do not pass secrets on the command line.")));
    assert!(out
        .findings
        .iter()
        .any(|f| f.message.contains("Rewrite the `gh api` invocation")));
    assert!(out
        .findings
        .iter()
        .any(|f| f.message.contains("Add `HEAD` to the `git push` command.")));
    assert_eq!(out.advisories.len(), 2);
}

#[test]
fn unless_any_args_exempts_graphql_and_abstains_on_ambiguous_dynamic_endpoint() {
    let compiled = gh_api_policy();
    let ok = scan_script(
        r#"
gh api graphql -f query='query { viewer { login } }'
gh api -X GET -f x=1 "$ENDPOINT"
gh api --method=GET -F per_page=100 "repos/${OWNER}/${REPO}/labels"
gh api --method "$METHOD" --method GET -f x=1 repos/my-org/my-repo/labels
"#,
        &compiled,
    );
    assert!(ok.is_empty(), "expected no hits, got {ok:?}");

    let definite = scan_script(
        r#"
gh api -f x=1 "repos/${OWNER}/${REPO}/labels"
gh api -f x=1 "${OWNER}/labels"
gh api -f x=1 "g${A}zz${B}l"
gh api -f x=1 -q graphql repos/my-org/my-repo/labels
gh api "graphql?foo=bar" -f query='query { viewer { login } }'
gh api -f x=1 "$ " "$(echo x)"
"#,
        &compiled,
    );
    assert_eq!(definite.len(), 7, "{definite:?}");
    assert!(matches!(
        definite[0].kind,
        HitKind::MissingAnyRequired { .. }
    ));
    assert!(matches!(definite[1].kind, HitKind::Unanalyzable { .. }));
    assert!(matches!(
        definite[2].kind,
        HitKind::MissingAnyRequired { .. }
    ));
    assert!(matches!(
        definite[3].kind,
        HitKind::MissingAnyRequired { .. }
    ));
    assert!(matches!(
        definite[4].kind,
        HitKind::MissingAnyRequired { .. }
    ));
    assert!(matches!(definite[5].kind, HitKind::ForbiddenArg { .. }));
    assert!(matches!(definite[6].kind, HitKind::Unanalyzable { .. }));

    for dynamic in [
        r#"gh api -f x=1 "$ENDPOINT""#,
        r#"gh api -f x=1 "${ENDPOINT:-${ALT}}""#,
        r#"gh api -f x=1 "graphql${SUFFIX}""#,
        r#"gh api -f x=1 "${PREFIX}graphql""#,
        r#"gh api -f x=1 "g${MID}l""#,
        r#"gh api -f x=1 "g${A}ap${B}l""#,
        r#"gh api -f x=1 "$$" "$(echo x)""#,
        r#"gh api -f x=1 "$(get_endpoint)""#,
        r#"gh api -f x=1 `get_endpoint`"#,
        r#"gh api -f x=1 "${{ inputs.endpoint }}""#,
        r#"gh api -f x=1 $EXTRA"#,
    ] {
        let hits = scan_script(dynamic, &compiled);
        assert_eq!(
            hits.len(),
            1,
            "expected 1 advisory for `{dynamic}`, got {hits:?}"
        );
        assert!(
            matches!(hits[0].kind, HitKind::Unanalyzable { .. }),
            "expected Unanalyzable for `{dynamic}`, got {hits:?}"
        );
    }
}

#[test]
fn expanded_steps_keep_source_locations_and_possible_exports() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-run-command-policy/fixture/expanded-steps.yml"
    ));
    let value = serde_yaml::from_str(source).unwrap();
    let path = ".github/workflows/build.yml";
    let docker = crate::docker_host_ports::check_parsed(path, source, &value, false);
    let lines = |hits: &[no_mistakes_rule_kernel::finding::RuleFinding]| {
        hits.iter().map(|hit| hit.line).collect::<Vec<_>>()
    };
    assert_eq!(lines(&docker), [16, 17]);
    let check = |policy| {
        check_parsed(
            path,
            source,
            false,
            &value,
            &compile_yaml(policy),
            Unanalyzable::Advise,
            None,
        )
    };
    let flags = check("commands: [{command: [docker, run], requireArgs: [--rm]}]");
    assert_eq!(lines(&flags.findings), [16, 17]);
    let environment = check("commands: [{command: [docker, run], requireEnv: [TOKEN]}]");
    assert!(
        environment.findings.is_empty(),
        "{:?}",
        environment.findings
    );
    assert_eq!(lines(&environment.advisories), [16, 17]);
}

#[test]
fn matrix_commands_preserve_comments_and_projected_arguments() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-run-command-policy/fixture/matrix-projection.yml"
    ));
    let value = serde_yaml::from_str(source).unwrap();
    let path = ".github/workflows/projected.yml";
    let docker = crate::docker_host_ports::check_parsed(path, source, &value, false);
    let policy = compile_yaml("commands: [{command: [docker, run], requireArgs: [--rm]}]");
    let flags = check_parsed(
        path,
        source,
        false,
        &value,
        &policy,
        Unanalyzable::Advise,
        None,
    );
    assert!(flags.findings.is_empty(), "{:?}", flags.findings);
    assert!(docker.is_empty(), "{docker:?}");
    assert!(flags.advisories.iter().any(|hit| hit.line == 21));
    assert!(flags.advisories.iter().any(|hit| hit.line == 33));
}

#[test]
fn matrix_commands_keep_pending_heredoc_boundaries() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-run-command-policy/fixture/matrix-heredoc.yml"
    ));
    let value = serde_yaml::from_str(source).unwrap();
    let path = ".github/workflows/heredoc.yml";
    let docker = crate::docker_host_ports::check_parsed(path, source, &value, false);
    let policy = compile_yaml("commands: [{command: [docker, run], requireArgs: [--rm]}]");
    let flags = check_parsed(
        path,
        source,
        false,
        &value,
        &policy,
        Unanalyzable::Advise,
        None,
    );
    for hits in [docker, flags.findings] {
        assert_eq!(
            hits.iter().map(|hit| hit.line).collect::<Vec<_>>(),
            [10, 14],
            "{hits:?}"
        );
        assert!(
            hits.iter()
                .all(|hit| !hit.message.contains("matrix.command")),
            "{hits:?}"
        );
    }
}
