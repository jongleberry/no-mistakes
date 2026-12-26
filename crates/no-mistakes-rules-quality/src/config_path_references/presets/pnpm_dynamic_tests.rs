use super::*;
use no_mistakes_actions_engine::shell_words::bash_bounds::collapse_substitutions;
use std::borrow::Cow;

fn run_push(rel_files: &[String], script: &str) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    let yaml = format!("jobs:\n  check:\n    steps:\n      - run: |\n          {script}\n");
    let document: serde_yaml::Value = serde_yaml::from_str(&yaml).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let rel = ".github/workflows/ci.yml";
    let (mut findings, mut unread) = (Vec::new(), Vec::new());
    for filter in workspace_filters(&document) {
        push_filter(
            root,
            &root.join(rel),
            rel,
            rel_files,
            (&mut findings, &mut unread, &|_| None),
            filter,
        )
        .unwrap();
    }
    (findings, unread)
}

#[test]
fn dynamic_word_table_before_filter_reports_missing_and_allows_existing() {
    let cases = [
        ("variable", "$FLAGS", "$FLAGS", "$DIR", "$REF"),
        (
            "expression",
            "${{ inputs.flags }}",
            "${{inputs.flags}}",
            "${{ inputs.dir }}",
            "${{ github.base_ref }}",
        ),
        (
            "command substitution",
            "$(cat .pnpm-flags)",
            "$(cat .pnpm-flags)",
            "$(git rev-parse --show-toplevel)",
            "$(git merge-base origin/main HEAD)",
        ),
        (
            "backticks",
            "`cat .pnpm-flags`",
            "`cat .pnpm-flags`",
            "`git rev-parse --show-toplevel`",
            "`git merge-base origin/main HEAD`",
        ),
        (
            "arithmetic expansion",
            "$(( N + 1 ))",
            "$(( N + 1 ))",
            "$(( 1 + 1 ))",
            "$(( 1 + 1 ))",
        ),
    ];
    let files = vec!["apps/web/package.json".to_string()];
    for (kind, bare, expected_before, dir, ref_expr) in cases {
        let bare_missing = format!("pnpm {bare} --filter ./apps/gone build");
        let (findings, unread) = run_push(&files, &bare_missing);
        assert!(findings.is_empty(), "{kind} bare missing findings");
        assert_eq!(unread.len(), 1, "{kind} bare missing unread");
        assert!(
            unread[0].message.contains(&format!("`{expected_before}`")),
            "{kind}: {}",
            unread[0].message
        );
        assert!(
            unread[0].message.contains("may name a script"),
            "{kind}: {}",
            unread[0].message
        );

        let bare_existing = format!("pnpm {bare} --filter ./apps/web build");
        let (findings, unread) = run_push(&files, &bare_existing);
        assert!(
            findings.is_empty() && unread.is_empty(),
            "{kind} bare existing should stay quiet: {findings:?} {unread:?}"
        );

        let cd_existing = format!("cd apps && pnpm {bare} --filter ./web build");
        let (findings, unread) = run_push(&files, &cd_existing);
        assert!(
            findings.is_empty() && unread.is_empty(),
            "{kind} bare existing after cd should stay quiet: {findings:?} {unread:?}"
        );

        let c_missing = format!("pnpm -C {dir} --filter ./apps/gone build");
        let (findings, unread) = run_push(&files, &c_missing);
        assert!(findings.is_empty(), "{kind} -C missing findings");
        assert_eq!(unread.len(), 1, "{kind} -C missing unread");
        assert!(
            unread[0]
                .message
                .contains("starts in a folder that is only known when it runs"),
            "{kind}: {}",
            unread[0].message
        );

        let opt_existing = format!("pnpm -C {dir} --filter ./apps/web build");
        let (findings, unread) = run_push(&files, &opt_existing);
        assert!(
            findings.is_empty() && unread.is_empty(),
            "{kind} -C existing should stay quiet: {findings:?} {unread:?}"
        );

        let prior_selector = format!("pnpm --filter ...[{ref_expr}] --filter ./apps/gone build");
        let (findings, unread) = run_push(&files, &prior_selector);
        assert_eq!(findings.len(), 1, "{kind} prior selector finding");
        assert!(unread.is_empty(), "{kind} prior selector unread");
        assert_eq!(findings[0].target.as_deref(), Some("./apps/gone"), "{kind}");
    }
}

#[test]
fn substitutions_in_option_values_and_single_quotes() {
    let files = vec!["apps/web/package.json".to_string()];
    for script in [
        "pnpm --reporter $(echo append-only) --filter ./apps/gone build",
        "pnpm --lockfile-dir $(git rev-parse --show-toplevel) --filter ./apps/gone build",
        "pnpm --workspace-concurrency $(( N + 1 )) --filter ./apps/gone build",
    ] {
        let (findings, unread) = run_push(&files, script);
        assert_eq!(findings.len(), 1, "{script}");
        assert!(unread.is_empty(), "{script}");
        assert_eq!(
            findings[0].target.as_deref(),
            Some("./apps/gone"),
            "{script}"
        );
    }
    let quoted = "pnpm --filter 'foo $(a b)'";
    assert!(matches!(collapse_substitutions(quoted).text, Cow::Borrowed(s) if s == quoted));
}

#[test]
fn unquoted_braces_are_ignored_quoted_stay_folders_and_guards_keep_written_text() {
    let files = vec!["apps/web/package.json".to_string()];
    for quiet in [
        "pnpm --filter=@acme/{web,api} build",
        "pnpm --filter @acme/{web,api} build",
        "pnpm --filter=@acme/{1..3} build",
        r#"test -d "./apps/$(pick)" && pnpm --filter "./apps/$(pick)" build"#,
        r#"pnpm --filter "$(git diff --name-only | awk -F/ '{print $2}')" build"#,
        r#"pnpm --filter "$(jq -r '.[] | {name}' x.json)" build"#,
        r#"pnpm --filter "@acme/$(git diff --name-only | awk '{print $2}')" build"#,
        r#"pnpm --filter "...[$(git merge-base HEAD '@{u}')]" build"#,
        r#"pnpm --filter "[$(git rev-parse 'HEAD^{commit}')]" build"#,
    ] {
        let (findings, unread) = run_push(&files, quiet);
        assert!(
            findings.is_empty() && unread.is_empty(),
            "{quiet}: {findings:?} {unread:?}"
        );
    }
    for quoted in [
        r#"pnpm --filter "{a,b}" build"#,
        "pnpm --filter='{a,b}' build",
    ] {
        let (findings, unread) = run_push(&files, quoted);
        assert_eq!(findings.len(), 1, "{quoted}");
        assert!(unread.is_empty(), "{quoted}");
        assert_eq!(findings[0].target.as_deref(), Some("a,b"), "{quoted}");
    }
    let (findings, unread) = run_push(&files, r#"pnpm --filter "./apps/$(pick)" build"#);
    assert!(findings.is_empty(), "{findings:?}");
    assert_eq!(unread.len(), 1, "{unread:?}");
    assert!(
        unread[0].message.contains("./apps/$(pick)"),
        "{}",
        unread[0].message
    );
}
