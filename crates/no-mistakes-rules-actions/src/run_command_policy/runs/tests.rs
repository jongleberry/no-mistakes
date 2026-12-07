use super::{check_parsed, check_shell_source};
use crate::run_command_policy::judge::{scan_script, HitKind};
use crate::run_command_policy::options::tests::compile_yaml;
use crate::run_command_policy::options::CompiledOptions;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

fn gh_api_policy() -> CompiledOptions {
    compile_yaml(
        r#"
commands:
  - command: [gh, api]
    valueFlags: [-f, -F, --field, --raw-field, -X, --method, -H, --header, -q, --jq]
    whenAnyArgs: [-f, -F, --field, --raw-field]
    unlessAnyArgs: [graphql]
    requireAnyArgs: [--method, -X]
    message: "Specify --method or -X with field flags."
  - command: [gh, api]
    valueFlags: [-f, -F, --field, --raw-field, -X, --method, -H, --header, -q, --jq]
    forbidArgPatterns:
      - pattern: '[?]'
        scope: positional
    message: "Avoid query strings in gh api endpoints."
"#,
    )
}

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
fn flag_matching_skips_consumed_values_and_rejects_empty_required_values() {
    let compiled = gh_api_policy();
    let bad = scan_script(
        r#"
gh api -f x=1 -H "-X: custom" repos/my-org/my-repo/labels
gh api --method= -f x=1 repos/my-org/my-repo/labels
gh api -X= -f x=1 repos/my-org/my-repo/labels
gh api -X "" -f x=1 repos/my-org/my-repo/labels
gh api -f x=1 repos/my-org/my-repo/labels -X
"#,
        &compiled,
    );
    assert_eq!(bad.len(), 5, "{bad:?}");
    assert!(bad
        .iter()
        .all(|h| matches!(h.kind, HitKind::MissingAnyRequired { .. })));

    let dynamic_methods = scan_script(
        r#"
gh api --method "$METHOD" -f x=1 repos/my-org/my-repo/labels
gh api --method="$METHOD" -f x=1 repos/my-org/my-repo/labels
gh api -X="$METHOD" -f x=1 repos/my-org/my-repo/labels
gh api -X"$METHOD" -f x=1 repos/my-org/my-repo/labels
gh api --method="${{ inputs.method }}" -f x=1 repos/my-org/my-repo/labels
"#,
        &compiled,
    );
    assert_eq!(dynamic_methods.len(), 5, "{dynamic_methods:?}");
    assert!(dynamic_methods
        .iter()
        .all(|h| matches!(h.kind, HitKind::Unanalyzable { .. })));

    let ok = scan_script(
        r#"
gh api --jq -f repos/my-org/my-repo/labels
gh api -X=GET -f x=1 repos/my-org/my-repo/labels
gh api --method="P${REST}" -f x=1 repos/my-org/my-repo/labels
"#,
        &compiled,
    );
    assert!(ok.is_empty(), "{ok:?}");
}

#[test]
fn covers_multi_token_matchers_flag_pair_mismatches_and_shell_source_policies() {
    let compiled = compile_yaml(
        r#"
commands:
  - command: [git, commit]
    valueFlags: [-c]
    requireArgs:
      - [-c, core.hooksPath=/dev/null]
  - command: [git, push]
    valueFlags: [-c]
    whenAnyArgs: [origin]
    requireArgs: [HEAD, [foo, bar]]
  - command: [tool, run]
    requireArgs: [--strict, [-o, a, b]]
"#,
    );
    assert!(scan_script(
        "git push origin HEAD foo bar\ntool run --strict -o a b\n",
        &compiled
    )
    .is_empty());

    let bad = scan_script(
        r#"
git -c other commit -m hi
git -c=other commit -m hi
git -cother commit -m hi
git -c="other/$X" commit -m hi
git -c"other/$X" commit -m hi
git commit -c
tool run -o a c
git push origin HEAD foo baz
"#,
        &compiled,
    );
    assert!(bad.len() >= 8, "{bad:?}");
    assert!(bad
        .iter()
        .all(|h| matches!(h.kind, HitKind::MissingRequired { .. })));

    for script in [
        r#"git -c "$OPT" commit -m hi"#,
        r#"git -c="$OPT" commit -m hi"#,
        r#"git -c"$OPT" commit -m hi"#,
        r#"git push "$REMOTE" main"#,
        r#"git push origin $EXTRA"#,
    ] {
        let hits = scan_script(script, &compiled);
        assert_eq!(
            hits.len(),
            1,
            "expected 1 advisory for `{script}`, got {hits:?}"
        );
        assert!(matches!(hits[0].kind, HitKind::Unanalyzable { .. }));
    }

    let report_diag = check_shell_source(
        "scripts/run.sh",
        "\u{feff}git -c \"$OPT\" commit -m hi\ntool run\n",
        &compiled,
        Unanalyzable::Report,
        None,
    );
    assert_eq!(report_diag.findings.len(), 3, "{:?}", report_diag.findings);
    assert!(report_diag.advisories.is_empty());

    let ignore_diag = check_shell_source(
        "scripts/run.sh",
        "git -c \"$OPT\" commit -m hi\n",
        &compiled,
        Unanalyzable::Ignore,
        None,
    );
    assert!(ignore_diag.findings.is_empty() && ignore_diag.advisories.is_empty());
}

#[test]
fn multi_token_dynamic_words_and_value_flags_stay_sound() {
    let when_gate = compile_yaml(
        "commands:\n  - command: [git, push]\n    whenAnyArgs: [[origin, main]]\n    requireArgs: [--force-with-lease]\n",
    );
    assert!(matches!(
        scan_script(r#"git push "$REMOTE" main"#, &when_gate)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(scan_script("git push upstream feature", &when_gate).is_empty());
    assert!(matches!(
        scan_script("git push origin main", &when_gate)[0].kind,
        HitKind::MissingRequired { .. }
    ));

    let unless_gate = compile_yaml(
        "commands:\n  - command: [git, push]\n    unlessAnyArgs: [[origin, main]]\n    requireArgs: [--force-with-lease]\n",
    );
    assert!(matches!(
        scan_script(r#"git push "$REMOTE" main"#, &unless_gate)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(scan_script("git push origin main", &unless_gate).is_empty());
    assert!(matches!(
        scan_script("git push upstream feature", &unless_gate)[0].kind,
        HitKind::MissingRequired { .. }
    ));

    let required = compile_yaml(
        "commands:\n  - command: [git, push]\n    requireArgs: [[origin, main]]\n  - command: [tool, run]\n    requireArgs: [[--opt, alpha, beta]]\n",
    );
    assert!(scan_script("git push origin main", &required).is_empty());
    assert!(matches!(
        scan_script(r#"git push "$REMOTE" main"#, &required)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(matches!(
        scan_script("git push upstream feature", &required)[0].kind,
        HitKind::MissingRequired { .. }
    ));
    assert!(scan_script("tool run --opt alpha beta", &required).is_empty());
    assert!(matches!(
        scan_script(r#"tool run --opt "$NAME" beta"#, &required)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(matches!(
        scan_script("tool run --opt other beta", &required)[0].kind,
        HitKind::MissingRequired { .. }
    ));

    let flags = compile_yaml(
        "commands:\n  - command: [tool, run]\n    valueFlags: [--label]\n    whenAnyArgs: [--write]\n    requireArgs: [--confirm]\n  - command: [tool, emit]\n    valueFlags: [--label]\n    requireArgs: [[-o, a, b]]\n  - command: [gh, api]\n    valueFlags: [-f, -F, --field, --raw-field, -X, --method]\n    unlessAnyArgs: [graphql]\n    requireAnyArgs: [--method, -X]\n",
    );
    assert!(matches!(
        scan_script(r#"tool run --label "--" --write"#, &flags)[0].kind,
        HitKind::MissingRequired { .. }
    ));
    assert!(scan_script(r#"tool run -- --write"#, &flags).is_empty());
    assert!(matches!(
        scan_script(r#"tool emit --label "-o" a b"#, &flags)[0].kind,
        HitKind::MissingRequired { .. }
    ));
    assert!(scan_script("tool emit -o a b", &flags).is_empty());
    assert!(matches!(
        scan_script(r#"gh api -f x=1 "$1zz""#, &flags)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(matches!(
        scan_script(r#"gh api -f x=1 "$1""#, &flags)[0].kind,
        HitKind::Unanalyzable { .. }
    ));

    let dyn_gates = compile_yaml(
        "commands:\n  - command: [tool, run]\n    valueFlags: [--label]\n    whenAnyArgs: [--write]\n    requireArgs: [--confirm]\n  - command: [tool, emit]\n    valueFlags: [--label]\n    unlessAnyArgs: [exempt]\n    requireArgs: [--strict]\n",
    );
    assert!(matches!(
        scan_script(r#"tool run "$MODE""#, &dyn_gates)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(scan_script("tool run resource", &dyn_gates).is_empty());
    assert!(scan_script("tool run --write --confirm", &dyn_gates).is_empty());
    assert!(matches!(
        scan_script("tool run --write", &dyn_gates)[0].kind,
        HitKind::MissingRequired { .. }
    ));
    assert!(matches!(
        scan_script(r#"tool emit "$OPT" exempt"#, &dyn_gates)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(scan_script("tool emit exempt", &dyn_gates).is_empty());
    assert!(matches!(
        scan_script("tool emit --label exempt resource", &dyn_gates)[0].kind,
        HitKind::MissingRequired { .. }
    ));
}
