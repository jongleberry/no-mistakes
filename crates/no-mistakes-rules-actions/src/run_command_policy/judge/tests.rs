use super::{scan_script, HitKind};
use crate::download_integrity::words;
use crate::run_command_policy::options::tests::{compile_yaml, default_policy};

#[test]
fn detects_required_and_forbidden_arguments_across_forms() {
    let compiled = default_policy();
    let hits = scan_script(
        r#"
gh api -f x=1 repos/my-org/my-repo/labels
gh api --field=x=1 repos/my-org/my-repo/labels
gh api -fx=1 repos/my-org/my-repo/labels
gh api "repos/my-org/my-repo/labels?per_page=100"
gh api -- "repos/my-org/my-repo/labels?per_page=100"
git commit -m "chore: update"
git -C subdir commit -m "chore: update"
git commit -- -c core.hooksPath=/dev/null
"#,
        &compiled,
    );
    assert_eq!(hits.len(), 8);
    assert!(matches!(hits[0].kind, HitKind::MissingAnyRequired { .. }));
    assert!(matches!(hits[1].kind, HitKind::MissingAnyRequired { .. }));
    assert!(matches!(hits[2].kind, HitKind::MissingAnyRequired { .. }));
    assert!(matches!(hits[3].kind, HitKind::ForbiddenArg { .. }));
    assert!(matches!(hits[4].kind, HitKind::ForbiddenArg { .. }));
    assert!(matches!(hits[5].kind, HitKind::MissingRequired { .. }));
    assert!(matches!(hits[6].kind, HitKind::MissingRequired { .. }));
    assert!(matches!(hits[7].kind, HitKind::MissingRequired { .. }));
}

#[test]
fn accepts_compliant_attached_inline_and_wrapper_forms() {
    let compiled = default_policy();
    let hits = scan_script(
        r#"
gh api --method GET -f x=1 repos/my-org/my-repo/labels
gh api --method=GET -F per_page=100 repos/my-org/my-repo/labels
gh api -X GET -f x=1 repos/my-org/my-repo/labels
gh api -XGET -f x=1 repos/my-org/my-repo/labels
gh api repos/my-org/my-repo/labels
gh api --method GET -f "q=a?b" --jq '.x?' repos/my-org/my-repo/labels
git -c core.hooksPath=/dev/null commit -m "chore: update"
git -c=core.hooksPath=/dev/null commit -m "chore: update"
git -ccore.hooksPath=/dev/null commit -m "chore: update"
git -C sub -c core.hooksPath=/dev/null commit -m "chore: update"
git status
echo 'gh api -f x=1 repos/my-org/my-repo/labels'
echo '$(gh api -f x=1 repos/my-org/my-repo/labels)'
"#,
        &compiled,
    );
    assert!(hits.is_empty(), "expected no findings, got {}", hits.len());
}

#[test]
fn inspects_nested_shell_c_and_command_substitutions() {
    let compiled = default_policy();
    let hits = scan_script(
        r#"
OUT=$(gh api -f x=1 repos/my-org/my-repo/labels)
sh -ec 'git commit -m "nested"'
echo $(( 1 + 2 ))
"#,
        &compiled,
    );
    assert_eq!(hits.len(), 2, "{hits:?}");
    assert_eq!(hits[0].line, 2);
    assert!(matches!(hits[0].kind, HitKind::MissingAnyRequired { .. }));
    assert_eq!(hits[1].line, 3);
    assert!(matches!(hits[1].kind, HitKind::MissingRequired { .. }));
}

#[test]
fn abstains_on_dynamic_commands_eval_and_unterminated_syntax() {
    let compiled = default_policy();
    for script in [
        "$CMD api -f x=1 repos/my-org/my-repo/labels",
        "\"$CMD\" commit -m hi",
        "${{ inputs.cli }} api repos/my-org/my-repo/labels",
        "eval \"gh api -f x=1 repos/my-org/my-repo/labels\"",
        "bash -c \"$SCRIPT\"",
        "git \"$SUBCMD\" -m hi",
        "gh api $EXTRA_FLAGS repos/my-org/my-repo/labels",
        "git commit \"${GIT_FLAGS[@]}\" -m hi",
        "gh api \"unterminated",
        "cat <<EOF\nhello",
        "OUT=$(gh api",
    ] {
        let hits = scan_script(script, &compiled);
        assert!(
            !hits.is_empty()
                && hits
                    .iter()
                    .all(|hit| matches!(hit.kind, HitKind::Unanalyzable { .. })),
            "expected abstention for `{script}`"
        );
    }
}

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
fn abstains_on_literal_script_paths_not_matching_any_policy_command() {
    let compiled = default_policy();
    for script in [
        r#"$GITHUB_ACTION_PATH/build-images.sh --tag "$TAG""#,
        r#""$GITHUB_ACTION_PATH/build-images.sh" --tag "$TAG""#,
        r#"${GITHUB_ACTION_PATH}/scripts/deploy.sh --env staging"#,
        r#"${{ github.action_path }}/scripts/publish.sh"#,
        r#"$ACTION_DIR\scripts\build.cmd --release"#,
    ] {
        let hits = scan_script(script, &compiled);
        assert!(
            hits.is_empty(),
            "expected abstention for `{script}`, got {hits:?}"
        );
    }
    for script in [
        r#"$BIN_DIR/gh api -f x=1 repos/my-org/my-repo/labels"#,
        r#"$BIN_DIR/bash -c "$SCRIPT""#,
        r#"$BIN_DIR/dash -c "gh api -f x=1 repos/my-org/my-repo/labels""#,
        r#"$BIN_DIR/ksh -c "gh api -f x=1 repos/my-org/my-repo/labels""#,
        r#"$BIN_DIR/fish -c "gh api -f x=1 repos/my-org/my-repo/labels""#,
        r#"$BIN_DIR/pwsh -c "gh api -f x=1 repos/my-org/my-repo/labels""#,
        r#"$BIN_DIR/env gh api -f x=1 repos/my-org/my-repo/labels"#,
        r#"$BIN_DIR/sudo gh api -f x=1 repos/my-org/my-repo/labels"#,
        r#"$BIN_DIR/xargs gh api -f x=1 repos/my-org/my-repo/labels"#,
        r#"$BIN_DIR/nohup gh api -f x=1 repos/my-org/my-repo/labels"#,
        r#"$BIN_DIR/time gh api -f x=1 repos/my-org/my-repo/labels"#,
        r#"$BIN_DIR/exec gh api -f x=1 repos/my-org/my-repo/labels"#,
        r#"$GITHUB_ACTION_PATH/$TOOL --flag"#,
        r#"$GITHUB_ACTION_PATH/run-${TOOL}.sh"#,
        r#"${TOOL} --flag"#,
        r#"$(echo /bin/build.sh) --flag"#,
        r#"`echo /bin/build.sh` --flag"#,
        r#"${FOO:-/bin/build.sh} --flag"#,
        r#"$DIR/* --flag"#,
        r#"$DIR/ --flag"#,
    ] {
        let hits = scan_script(script, &compiled);
        assert!(
            !hits.is_empty()
                && hits
                    .iter()
                    .all(|h| matches!(h.kind, HitKind::Unanalyzable { .. })),
            "expected advisory for `{script}`, got {hits:?}"
        );
    }
    let nested = scan_script(
        r#"$GITHUB_ACTION_PATH/build-images.sh --tag "$(gh api -f x=1 repos/my-org/my-repo/labels)""#,
        &compiled,
    );
    assert_eq!(nested.len(), 1, "{nested:?}");
    assert!(matches!(nested[0].kind, HitKind::MissingAnyRequired { .. }));
}

#[test]
fn covers_shell_c_backticks_nesting_and_matcher_edges() {
    let compiled = default_policy();
    let hits = scan_script(
        r#"
FOO=bar
bash scripts/build.sh
bash -e
bash -o errexit -c 'git commit -m hi'
bash --command 'gh api -f x=1 repos/o/r'
echo $(echo $(echo $(echo $(echo $(git commit -m deep)))))
echo $(echo $(echo $(echo $(bash -c 'git commit -m deep'))))
OUT=`gh api -f x=1 repos/o/r`
`echo gh` api repos/o/r
gh "$SUBCMD" repos/o/r
git -- commit -m hi
git -c
git
gh api -f x=1 $EXTRA repos/o/r
git commit "$@" -m hi
git commit "$*" -m hi
git commit "${FLAGS[*]}" -m hi
gh api -- repos/o/r "repos/o/r?a=1"
"#,
        &compiled,
    );
    assert!(hits
        .iter()
        .any(|h| matches!(h.kind, HitKind::MissingRequired { .. })));
    assert!(hits
        .iter()
        .any(|h| matches!(h.kind, HitKind::MissingAnyRequired { .. })));
    assert!(hits
        .iter()
        .any(|h| matches!(h.kind, HitKind::ForbiddenArg { .. })));
    assert!(hits
        .iter()
        .any(|h| matches!(h.kind, HitKind::Unanalyzable { .. })));
}

#[test]
fn only_command_policy_opts_into_quoted_variadic_fields() {
    let script = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-run-command-policy/fixture/quoted-scalar/field-count.sh"
    ));
    let ordinary = words::parse(script);
    let policy = words::parse_with_quoted_variadics(script);
    let variable_slots = |parsed: words::Parse| {
        parsed
            .commands
            .iter()
            .enumerate()
            .filter(|(_, command)| command.words[1].expansion_may_split)
            .map(|(index, _)| index + 1)
            .collect::<Vec<_>>()
    };
    assert_eq!(variable_slots(ordinary), [5, 13, 14]);
    assert_eq!(variable_slots(policy), [1, 2, 3, 5, 8, 9, 11, 12, 13, 14]);
}
