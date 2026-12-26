use super::*;
use tests::*;

#[test]
fn abstains_on_literal_script_paths_not_matching_any_policy_command() {
    let compiled = default_policy();
    for script in [
        r#"$GITHUB_ACTION_PATH/build-images.sh --tag "$TAG""#,
        r#""$GITHUB_ACTION_PATH/build-images.sh" --tag "$TAG""#,
        r#"${GITHUB_ACTION_PATH}/scripts/deploy.sh --env staging"#,
        r#"${{ github.action_path }}/scripts/publish.sh"#,
    ] {
        let hits = scan_script(script, &compiled);
        assert!(
            hits.is_empty(),
            "expected abstention for `{script}`, got {hits:?}"
        );
    }
    // Windows steps keep backslashes literal (`literal_backslash = true`).
    let win_script = r#"$ACTION_DIR\scripts\build.cmd --release"#;
    let win_hits = scan_script_with_env(win_script, &compiled, &EnvState::default().reading(true));
    assert!(
        win_hits.is_empty(),
        "expected abstention for `{win_script}`, got {win_hits:?}"
    );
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
