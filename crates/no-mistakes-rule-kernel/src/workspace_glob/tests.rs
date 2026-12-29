use super::{expand_brace_ranges, split_workspace_pattern, WorkspaceGlob, WorkspaceGlobSet};
use std::path::Path;

#[test]
fn expands_numeric_brace_ranges() {
    assert_eq!(
        expand_brace_ranges("shards/shard-{1..3}"),
        "shards/shard-{1,2,3}"
    );
    assert_eq!(expand_brace_ranges("pkg-{01..03}"), "pkg-{01,02,03}");
    assert_eq!(expand_brace_ranges("pkg-{-02..-01}"), "pkg-{-02,-01}");
    assert_eq!(expand_brace_ranges("pkg-{3..1}"), "pkg-{3,2,1}");
    assert_eq!(expand_brace_ranges("pkg-{1..5..2}"), "pkg-{1,3,5}");
    assert_eq!(expand_brace_ranges("pkg-{-1..1}"), "pkg-{-1,0,1}");
    assert_eq!(expand_brace_ranges("pkg-{2..2}"), "pkg-2");
    assert_eq!(expand_brace_ranges("{a,shard-{1..2}}"), "{a,shard-{1,2}}");
    // Escaped, character-class, non-numeric, zero-step, or oversized ranges stay untouched.
    assert_eq!(expand_brace_ranges(r"pkg-\{1..2\}"), r"pkg-\{1..2\}");
    assert_eq!(
        expand_brace_ranges(r"pkg-[!\]a-z]{1..2}"),
        r"pkg-[!\]a-z]{1,2}"
    );
    assert_eq!(expand_brace_ranges("pkg-[unclosed"), "pkg-[unclosed");
    assert_eq!(expand_brace_ranges("pkg-{a..c}"), "pkg-{a..c}");
    assert_eq!(expand_brace_ranges("pkg-{1..5..0}"), "pkg-{1..5..0}");
    assert_eq!(expand_brace_ranges("pkg-{1..5000}"), "pkg-{1..5000}");
    assert_eq!(expand_brace_ranges("pkg-{1..2..3..4}"), "pkg-{1..2..3..4}");
}

#[test]
fn distinguishes_exclusion_bang_from_extglob_negation() {
    assert_eq!(
        split_workspace_pattern("!packages/ignored"),
        (true, "packages/ignored".to_string())
    );
    assert_eq!(
        split_workspace_pattern("!(ignored)"),
        (false, "!(ignored)".to_string())
    );
    assert_eq!(
        split_workspace_pattern("!(ignored)/pkg"),
        (false, "!(ignored)/pkg".to_string())
    );
    assert_eq!(
        split_workspace_pattern("!packages/!(keep)"),
        (true, "packages/!(keep)".to_string())
    );
}

#[test]
fn matches_brace_ranges_and_extglobs() {
    let set = WorkspaceGlobSet::build(
        &[
            "shards/shard-{1..2}".to_string(),
            "packages/!(ignored|tmp)".to_string(),
            "services/svc-*(a|b)".to_string(),
            "!packages/excluded".to_string(),
        ],
        false,
    )
    .unwrap();
    assert!(set.is_match("shards/shard-1"));
    assert!(set.is_match_path(Path::new("shards/shard-2")));
    assert!(!set.is_match("shards/shard-3"));

    assert!(set.is_match("packages/core"));
    assert!(!set.is_match("packages/ignored"));
    assert!(!set.is_match("packages/tmp"));
    assert!(!set.is_match("packages/core/nested"));

    assert!(set.is_match("services/svc-"));
    assert!(set.is_match("services/svc-a"));
    assert!(set.is_match("services/svc-aba"));
    assert!(!set.is_match("services/svc-c"));
}

#[test]
fn matches_extglob_variants_char_classes_and_double_star() {
    let plain = WorkspaceGlob::compile("shards/shard-{1..2}").unwrap();
    assert!(plain.is_match("shards/shard-1"));
    assert!(plain.is_match_path(Path::new("shards/shard-2")));

    let plus = WorkspaceGlob::compile("apps/+(web|api)-{1..2}").unwrap();
    assert!(plus.is_match("apps/web-1"));
    assert!(plus.is_match("apps/webapi-2"));
    assert!(!plus.is_match("apps/-1"));

    let opt = WorkspaceGlob::compile("libs/?(internal-)core").unwrap();
    assert!(opt.is_match("libs/core"));
    assert!(opt.is_match("libs/internal-core"));
    assert!(!opt.is_match("libs/internal-internal-core"));

    let one = WorkspaceGlob::compile("tools/@(lint|fmt)").unwrap();
    assert!(one.is_match("tools/lint"));
    assert!(one.is_match("tools/fmt"));
    assert!(!one.is_match("tools/lintfmt"));

    let deep = WorkspaceGlob::compile("**/!(ignored)").unwrap();
    assert!(deep.is_match("a"));
    assert!(deep.is_match("packages/a"));
    assert!(!deep.is_match("packages/ignored"));
    assert!(!deep.is_match(""));

    let complex = WorkspaceGlob::compile(r"pkg-[!\]0-9][a-z]/?*\-!(bad)").unwrap();
    assert!(complex.is_match("pkg-ab/xy-good"));
    assert!(!complex.is_match("pkg-1b/xy-good"));
    assert!(!complex.is_match("pkg-ab/xy-bad"));
    assert!(!complex.is_match("pkg-ab"));
}

#[test]
fn rejects_malformed_extglobs_and_supports_lossy_sets() {
    for bad in [
        "packages/!(unclosed",
        "packages/!(a)[",
        "packages/!(a)[\\",
        "packages/!(a){x",
        "packages/!(a))",
        "packages/!(a)}",
        "packages/!(a)/!(b",
    ] {
        assert!(WorkspaceGlob::compile(bad).is_err(), "{bad}");
    }
    assert!(WorkspaceGlobSet::build(&["packages/!(unclosed".to_string()], false).is_err());
    assert!(WorkspaceGlobSet::build(&["packages/[".to_string()], false).is_err());

    let lossy = WorkspaceGlobSet::build_lossy(
        &[
            "packages/!(unclosed".to_string(),
            "packages/[".to_string(),
            "packages/!(ignored)".to_string(),
        ],
        false,
    );
    assert!(lossy.is_match("packages/ok"));
    assert!(!lossy.is_match("packages/ignored"));
}

#[test]
fn brace_paths_next_to_extglob() {
    let mut cases = include_str!("../../../../test-cases/workspace-glob/brace-paths.txt").lines();
    let glob = WorkspaceGlob::compile(cases.next().unwrap()).unwrap();
    for case in cases {
        assert_eq!(glob.is_match(&case[1..]), case.starts_with('+'), "{case}");
    }
}

#[test]
fn vitest_grouped_globs_leave_workspace_parentheses_literal() {
    let workspace = WorkspaceGlob::compile("src/(tools)/@(a|b).ts").unwrap();
    assert!(workspace.is_match("src/(tools)/a.ts"));
    assert!(!workspace.is_match("src/tools/a.ts"));
    let vitest = super::VitestGlobSet::build(&["src/(tools)/@(a|b).ts".into()]).unwrap();
    assert!(vitest.is_match("src/tools/a.ts"));
    assert!(!vitest.is_match("src/(tools)/a.ts"));
    let too_deep = format!("{}a{}", "(".repeat(33), ")".repeat(33));
    assert!(super::VitestGlobSet::build(&[too_deep]).is_err());
    for invalid in ["src/+(a/b)", "src/(a", "src/+(a))"] {
        assert!(super::VitestGlobSet::build(&[invalid.into()]).is_err());
    }
}

#[test]
fn vitest_grouped_literal_braces_keep_their_delimiters() {
    let pattern = "src/{unit}/@(a|b).{1..2}.{test,spec}.ts";
    let filter = super::VitestGlobSet::build(&[pattern.into()]).unwrap();
    assert!(filter.is_match("src/{unit}/b.2.spec.ts"));
    assert!(!filter.is_match("src/unit/a.1.test.ts"));
    assert_eq!(
        super::grouped_witness(pattern).unwrap(),
        "src/{unit}/a.1.test.ts"
    );
}

#[test]
fn vitest_grouped_witness_uses_parsed_tokens() {
    for pattern in [
        "src/**/!(generated)/[a-c]?.@(spec|test).{ts,js}",
        "src/**/+(a|@(b|c)).ts",
        r"packages/\(web\)/**/(*.)+(spec|test).+(ts|js)",
    ] {
        let witness = super::grouped_witness(pattern).unwrap();
        let filter = super::VitestGlobSet::build(&[pattern.to_owned()]).unwrap();
        assert!(filter.is_match(&witness), "{pattern}: {witness}");
    }
}
