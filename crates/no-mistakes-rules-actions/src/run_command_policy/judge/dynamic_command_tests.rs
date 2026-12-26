use super::*;
use tests::*;

#[test]
fn apostrophes_in_heredocs_comments_and_ansi_c_strings_do_not_open_quotes() {
    let compiled = default_policy();
    for script in [
        "body=$(cat <<'EOF'\ndon't merge\nEOF\n)\ngit commit -m hi\n",
        "body=$(cat <<-EOF\n\tit's\n\tEOF\n)\ngit commit -m hi\n",
        "body=$(\n  # user's name\n  printf hello\n)\ngit commit -m hi\n",
        "body=$(printf '%s' $'it\\'s')\ngit commit -m hi\n",
        "body=$(printf '%s' $'A\\'s')\ngit commit -m hi\n",
        "body=$(cat <<<EOF\n)\ngit commit -m hi\n",
    ] {
        let hits = scan_script(script, &compiled);
        assert_eq!(hits.len(), 1, "{script:?}: {hits:?}");
        assert!(
            matches!(hits[0].kind, HitKind::MissingRequired { .. }),
            "{script:?}: {hits:?}"
        );
        assert_eq!(hits[0].line, script.lines().count(), "{script:?}");
    }
}

#[test]
fn quoted_parenthesis_in_substitution_stays_unanalyzable() {
    let compiled = default_policy();
    let hits = scan_script(
        r#"gh api --method="$( : ')' )" -f x=1 repos/my-org/my-repo/labels"#,
        &compiled,
    );
    assert!(
        matches!(
            hits.first().map(|hit| &hit.kind),
            Some(HitKind::Unanalyzable { .. })
        ),
        "{hits:?}"
    );
}

#[test]
fn dynamic_option_terminator_hides_a_later_required_flag() {
    let compiled = compile_yaml(
        r#"
commands:
  - command: [tool, run]
    requireArgs: [--strict]
"#,
    );
    let hidden = scan_script(r#"tool run "$STOP" --strict"#, &compiled);
    assert!(
        matches!(
            hidden.first().map(|hit| &hit.kind),
            Some(HitKind::Unanalyzable { .. })
        ),
        "{hidden:?}"
    );
    assert!(scan_script("tool run --strict", &compiled).is_empty());
    let missing = scan_script("tool run --loose", &compiled);
    assert!(
        matches!(
            missing.first().map(|hit| &hit.kind),
            Some(HitKind::MissingRequired { .. })
        ),
        "{missing:?}"
    );
}

#[test]
fn quoted_scalar_value_does_not_hide_missing_required_arg() {
    let compiled = default_policy();
    let hits = scan_script(
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/github-actions-run-command-policy/fixture/quoted-scalar/run.sh"
        )),
        &compiled,
    );
    assert_eq!(hits.len(), 2);
    assert!(matches!(hits[0].kind, HitKind::MissingRequired { .. }));
    assert!(matches!(hits[1].kind, HitKind::MissingAnyRequired { .. }));
}

#[test]
fn infers_value_flag_from_two_token_required_pair() {
    let compiled = compile_yaml(
        r#"
commands:
  - command: [git, commit]
    requireArgs:
      - [-c, core.hooksPath=/dev/null]
"#,
    );
    assert!(scan_script("git -c core.hooksPath=/dev/null commit -m hi", &compiled).is_empty());
    let bad = scan_script("git commit -m hi", &compiled);
    assert_eq!(bad.len(), 1);
    assert!(matches!(bad[0].kind, HitKind::MissingRequired { .. }));
}

#[test]
fn conditional_and_c_for_catch_trailing_commands_after_ampersand() {
    let compiled = default_policy();
    let cases = [
        r#"if [[ -n "$CI" ]]; then echo ok & git commit -m x; fi"#,
        r#"[[ -f x ]] && echo ok & git commit -m x"#,
        r#"if (( 1 )); then echo ok & git commit -m x; fi"#,
        r#"for (( i=0; i<1; i++ )); do echo ok & git commit -m x; done"#,
    ];
    for script in cases {
        let hits = scan_script(script, &compiled);
        assert!(
            hits.iter()
                .any(|hit| matches!(hit.kind, HitKind::MissingRequired { .. })),
            "{script}: {hits:?}"
        );
    }
}
