use super::*;
use tests::*;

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
