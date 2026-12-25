use super::*;
use tests::*;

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
