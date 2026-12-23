use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::path_filter::{GlobMatcher, ProjectScope, RulePathFilter, RuleScope};
use no_mistakes_rule_kernel::paths::{
    glob_below_directory, glob_in_directory, is_portably_absolute_path, normalize_discovery_path,
    rebase_glob, relative_slash_path, split_glob_directory,
};
use no_mistakes_rule_kernel::rule_ids::UNUSED_ALLOW_ENTRY;
use no_mistakes_rule_kernel::suppression::{
    retain_unsuppressed_with_index, suppress_domain_findings_with_source_files,
    suppress_domain_findings_with_source_locations, suppress_domain_findings_with_sources,
    suppress_rule_findings_with_sources, suppress_rule_findings_with_sources_except,
    DisableDirective, SuppressionDirective, SuppressionDirectiveKind, SuppressionIndex,
    SuppressionSources, SuppressionTarget,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

fn finding(rule: &str, file: &str, line: usize) -> RuleFinding {
    RuleFinding {
        rule: rule.to_string(),
        file: file.to_string(),
        line,
        message: format!("{rule} on {file}:{line}"),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

#[derive(Clone)]
struct MockIndex {
    directives: BTreeMap<(String, Option<u32>, bool), DisableDirective>,
}

impl MockIndex {
    fn single(rule: &str, line: Option<u32>, track_quotes: bool, d: DisableDirective) -> Self {
        let mut directives = BTreeMap::new();
        directives.insert((rule.to_string(), line, track_quotes), d);
        Self { directives }
    }
}

impl SuppressionIndex for MockIndex {
    fn matching(
        &self,
        rule: &str,
        line: Option<u32>,
        track_quotes: bool,
    ) -> Option<DisableDirective> {
        self.directives
            .get(&(rule.to_string(), line, track_quotes))
            .copied()
            .or_else(|| {
                self.directives
                    .get(&(rule.to_string(), None, track_quotes))
                    .copied()
            })
    }
}

struct MockSources<const ALLOW_ABS: bool> {
    files: BTreeMap<(PathBuf, bool), Arc<MockIndex>>,
    loads: AtomicUsize,
}

impl<const ALLOW_ABS: bool> MockSources<ALLOW_ABS> {
    fn new(entries: impl IntoIterator<Item = (PathBuf, bool, MockIndex)>) -> Self {
        let files = entries
            .into_iter()
            .map(|(path, abs, index)| ((path, abs), Arc::new(index)))
            .collect();
        Self {
            files,
            loads: AtomicUsize::new(0),
        }
    }

    fn load_count(&self) -> usize {
        self.loads.load(Ordering::SeqCst)
    }
}

impl<const ALLOW_ABS: bool> SuppressionSources for MockSources<ALLOW_ABS> {
    type Index = Arc<MockIndex>;
    const ALLOW_ABSOLUTE_PATHS: bool = ALLOW_ABS;

    fn load_index(&self, _root: &Path, candidate: &Path, is_absolute: bool) -> Option<Self::Index> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        self.files
            .get(&(candidate.to_path_buf(), is_absolute))
            .cloned()
    }
}

#[test]
fn paths_normalize_strip_verbatim_prefixes_and_detect_portable_absolutes() {
    assert_eq!(normalize_discovery_path(Path::new("")), Path::new("."));
    assert_eq!(
        normalize_discovery_path(Path::new("src/./a/../b.ts")),
        Path::new("src/b.ts")
    );
    #[cfg(windows)]
    assert_eq!(
        relative_slash_path(Path::new("/repo"), Path::new("/repo/src\\file.ts")),
        "src/file.ts"
    );
    #[cfg(not(windows))]
    assert_eq!(
        relative_slash_path(Path::new("/repo"), Path::new("/repo/src\\file.ts")),
        r"src\file.ts"
    );
    assert_eq!(
        relative_slash_path(
            Path::new(r"\\?\D:\repo\fixture"),
            Path::new(r"D:\repo\fixture\stale.yml")
        ),
        "stale.yml"
    );
    assert_eq!(
        relative_slash_path(Path::new(r"\\?\D:\repo"), Path::new(r"D:\other\file.yml")),
        "D:/other/file.yml"
    );
    assert_eq!(
        relative_slash_path(Path::new(r"\\?\D:\repo"), Path::new(r"D:\repo")),
        ""
    );
    assert_eq!(
        relative_slash_path(Path::new(r"\\?\"), Path::new("stale.yml")),
        "stale.yml"
    );
    assert_eq!(
        relative_slash_path(
            Path::new(r"\\?\UNC\server\share"),
            Path::new(r"\\?\UNC\server\share\dir\file.txt")
        ),
        "dir/file.txt"
    );
    assert!(is_portably_absolute_path(Path::new("/etc/hosts")));
    assert!(is_portably_absolute_path(Path::new("//server/share")));
    assert!(is_portably_absolute_path(Path::new(r"C:\repo\file.md")));
    assert!(is_portably_absolute_path(Path::new("C:/repo/file.md")));
    assert!(is_portably_absolute_path(Path::new(
        r"\\server\share\file.md"
    )));
    assert!(!is_portably_absolute_path(Path::new("docs/file.md")));
    assert!(!is_portably_absolute_path(Path::new("1:/not-drive")));
}

#[test]
fn glob_matcher_and_rule_path_filter_handle_scopes_and_errors() {
    let empty = GlobMatcher::new(&[], "empty").unwrap();
    assert!(empty.is_empty());
    assert!(!empty.is_match("src/a.ts"));

    let trimmed = GlobMatcher::new(&["./src/**/*.ts".to_string()], "rule include").unwrap();
    assert!(!trimmed.is_empty());
    assert!(trimmed.is_match("src/nested/a.ts"));
    assert!(!trimmed.is_match("docs/a.md"));

    let bad = GlobMatcher::new(&["[unclosed".to_string()], "rule `demo` include").unwrap_err();
    assert!(bad
        .to_string()
        .contains("rule `demo` include contains invalid glob `[unclosed`"));

    let include = vec!["src/**/*.ts".to_string()];
    let exclude = vec!["**/*.generated.ts".to_string()];
    let proj_include = vec!["src/**".to_string()];
    let proj_exclude = vec!["src/ignored/**".to_string()];
    let filter = RulePathFilter::new(
        Path::new("/repo"),
        RuleScope {
            id: "demo",
            include: &include,
            exclude: &exclude,
            repository: false,
            allow_external_projects: false,
        },
        [ProjectScope {
            name: "web",
            root: PathBuf::from("/repo/apps/web"),
            include: &proj_include,
            exclude: &proj_exclude,
        }],
    )
    .unwrap();
    assert!(filter.is_match(Path::new("apps/web/src/page.ts")));
    assert!(filter.is_match(Path::new("/repo/apps/web/src/page.ts")));
    assert!(!filter.is_match(Path::new("apps/web/src/page.generated.ts")));
    assert!(!filter.is_match(Path::new("apps/web/src/ignored/a.ts")));
    assert!(!filter.is_match(Path::new("apps/api/src/page.ts")));
    assert!(!filter.is_match(Path::new("/external/src/page.ts")));

    let repo_and_external = RulePathFilter::new(
        Path::new("/repo"),
        RuleScope {
            id: "demo",
            include: &[],
            exclude: &exclude,
            repository: true,
            allow_external_projects: true,
        },
        [ProjectScope {
            name: "ext",
            root: PathBuf::from("/external"),
            include: &[],
            exclude: &[],
        }],
    )
    .unwrap();
    assert!(repo_and_external.is_match(Path::new("/repo/root.ts")));
    assert!(repo_and_external.is_match(Path::new("/external/doc.md")));
    assert!(!repo_and_external.is_match(Path::new("/elsewhere/doc.md")));

    let bad_project = RulePathFilter::new(
        Path::new("/repo"),
        RuleScope {
            id: "demo",
            include: &[],
            exclude: &[],
            repository: true,
            allow_external_projects: false,
        },
        [ProjectScope {
            name: "web",
            root: PathBuf::from("/repo/apps/web"),
            include: &["[bad".to_string()],
            exclude: &[],
        }],
    )
    .err()
    .expect("invalid project glob must fail");
    assert!(bad_project.to_string().contains("project `web` include"));
}

#[test]
fn suppression_filters_cached_sources_handles_markdown_paths_and_bypasses_allow_audit() {
    let root = Path::new("/repo");
    let sources = Arc::new(MockSources::<false>::new([
        (
            PathBuf::from("/repo/src/app.ts"),
            false,
            MockIndex::single(
                "my-rule",
                Some(10),
                true,
                DisableDirective::NextLine { line: 9 },
            ),
        ),
        (
            PathBuf::from("/repo/docs/guide.md"),
            false,
            MockIndex::single(
                "doc-rule",
                Some(3),
                false,
                DisableDirective::File { line: 1 },
            ),
        ),
        (
            PathBuf::from("/repo/docs/page.mdx"),
            false,
            MockIndex::single(
                "doc-rule",
                Some(4),
                true,
                DisableDirective::Line { line: 4 },
            ),
        ),
    ]));

    let mut findings = vec![
        finding("my-rule", "src/app.ts", 10),
        finding("my-rule", "src/app.ts", 11),
        finding(UNUSED_ALLOW_ENTRY, "src/app.ts", 10),
        finding("already-done", "src/app.ts", 10),
        finding("doc-rule", "docs/guide.md", 3),
        finding("doc-rule", "docs/page.mdx", 4),
        finding("my-rule", "src/missing.ts", 1),
        finding("my-rule", "../escape.ts", 1),
        finding("my-rule", "/abs/outside.ts", 1),
    ];

    suppress_rule_findings_with_sources_except(root, &mut findings, &sources, &["already-done"]);
    let remaining: Vec<(&str, &str, usize)> = findings
        .iter()
        .map(|f| (f.rule.as_str(), f.file.as_str(), f.line))
        .collect();
    assert_eq!(
        remaining,
        vec![
            ("my-rule", "src/app.ts", 11),
            (UNUSED_ALLOW_ENTRY, "src/app.ts", 10),
            ("already-done", "src/app.ts", 10),
            ("my-rule", "src/missing.ts", 1),
            ("my-rule", "../escape.ts", 1),
            ("my-rule", "/abs/outside.ts", 1),
        ]
    );
    // src/app.ts loaded once (cached), docs/guide.md + docs/page.mdx + src/missing.ts once each;
    // ../escape.ts and /abs/outside.ts were rejected before load_index.
    assert_eq!(sources.load_count(), 4);

    let abs_sources = MockSources::<true>::new([(
        PathBuf::from("/abs/trusted.ts"),
        true,
        MockIndex::single("my-rule", Some(2), true, DisableDirective::Line { line: 2 }),
    )]);
    let mut abs_findings = vec![finding("my-rule", "/abs/trusted.ts", 2)];
    suppress_rule_findings_with_sources(root, &mut abs_findings, &abs_sources);
    assert!(abs_findings.is_empty());

    let direct_index = Arc::new(MockIndex::single(
        "doc-rule",
        Some(5),
        false,
        DisableDirective::Line { line: 5 },
    ));
    let mut direct = vec![
        finding("doc-rule", "README.markdown", 5),
        finding(UNUSED_ALLOW_ENTRY, "README.markdown", 5),
    ];
    retain_unsuppressed_with_index(&mut direct, &direct_index);
    assert_eq!(direct.len(), 1);
    assert_eq!(direct[0].rule, UNUSED_ALLOW_ENTRY);
}

#[test]
fn domain_suppression_records_accounting_provenance_and_component_identity() {
    let root = Path::new("/repo");
    let sources = MockSources::<false>::new([
        (
            PathBuf::from("/repo/src/a.ts"),
            false,
            MockIndex::single("rule-a", Some(2), true, DisableDirective::File { line: 1 }),
        ),
        (
            PathBuf::from("/repo/src/prov.ts"),
            false,
            MockIndex::single(
                "rule-b",
                Some(12),
                true,
                DisableDirective::NextLine { line: 11 },
            ),
        ),
        (
            PathBuf::from("/repo/src/file-prov.ts"),
            false,
            MockIndex::single("rule-c", None, true, DisableDirective::Line { line: 7 }),
        ),
    ]);

    let mut direct = vec![
        ("rule-a", "src/a.ts", Some(2), Some("Card")),
        ("rule-a", "src/kept.ts", Some(3), None),
    ];
    let suppressed = suppress_domain_findings_with_sources(root, &mut direct, &sources, |item| {
        SuppressionTarget {
            domain: "ui",
            rule: item.0,
            file: item.1,
            line: item.2,
            reason: "disallowed",
            identity: item.3,
        }
    });
    assert_eq!(direct.len(), 1);
    assert_eq!(suppressed.len(), 1);
    assert_eq!(suppressed[0].reason, "disallowed (component Card)");
    assert_eq!(suppressed[0].source_file, "src/a.ts");
    assert_eq!(
        suppressed[0].directive,
        SuppressionDirective {
            kind: SuppressionDirectiveKind::File,
            line: 1,
        }
    );

    let mut by_file = vec![("rule-c", "virtual/target", "src/file-prov.ts")];
    let file_suppressed = suppress_domain_findings_with_source_files(
        root,
        &mut by_file,
        &sources,
        |item| SuppressionTarget {
            domain: "sql",
            rule: item.0,
            file: item.1,
            line: None,
            reason: "reason",
            identity: None,
        },
        |item| Some(item.2),
    );
    assert!(by_file.is_empty());
    assert_eq!(file_suppressed[0].file, "virtual/target");
    assert_eq!(file_suppressed[0].source_file, "src/file-prov.ts");
    assert_eq!(
        file_suppressed[0].directive,
        SuppressionDirective {
            kind: SuppressionDirectiveKind::Line,
            line: 7,
        }
    );

    let mut by_loc = vec![("rule-b", "public/out.ts", Some(99), "src/prov.ts", Some(12))];
    let loc_suppressed = suppress_domain_findings_with_source_locations(
        root,
        &mut by_loc,
        &sources,
        |item| SuppressionTarget {
            domain: "sql",
            rule: item.0,
            file: item.1,
            line: item.2,
            reason: "bad query",
            identity: None,
        },
        |item| Some((item.3, item.4)),
    );
    assert!(by_loc.is_empty());
    assert_eq!(loc_suppressed[0].file, "public/out.ts");
    assert_eq!(loc_suppressed[0].line, Some(99));
    assert_eq!(loc_suppressed[0].source_file, "src/prov.ts");
    assert_eq!(
        loc_suppressed[0].directive,
        SuppressionDirective {
            kind: SuppressionDirectiveKind::NextLine,
            line: 11,
        }
    );
}

#[cfg(unix)]
#[test]
fn unix_suppression_treats_root_level_colon_paths_as_relative() {
    let root = Path::new("/repo");
    let sources = MockSources::<false>::new([(
        PathBuf::from("/repo/v:/legacy.js"),
        false,
        MockIndex::single("my-rule", Some(1), true, DisableDirective::File { line: 1 }),
    )]);
    let mut findings = vec![finding("my-rule", "v:/legacy.js", 1)];
    suppress_rule_findings_with_sources(root, &mut findings, &sources);
    assert!(findings.is_empty());
    assert_eq!(sources.load_count(), 1);
}

#[cfg(unix)]
#[test]
fn unix_relative_slash_path_preserves_literal_backslashes() {
    let root = Path::new("/repo");
    let nested = relative_slash_path(root, Path::new("/repo/v:/legacy.js"));
    let literal_backslash = relative_slash_path(root, Path::new(r"/repo/v:\legacy.js"));
    assert_eq!(nested, "v:/legacy.js");
    assert_eq!(literal_backslash, r"v:\legacy.js");
    assert_ne!(nested, literal_backslash);
}

#[test]
fn a_directory_joined_to_a_glob_names_only_itself() {
    for (directory, twin) in [
        ("app/plain", "app/plains"),
        ("app/[slug]", "app/s"),
        ("app/[user-id]", "app/u"),
        ("app/[...rest]", "app/r"),
        ("app/[[...rest]]", "app/r]"),
        ("app/(group)", "app/group"),
        ("app/{a,b}", "app/a"),
        ("app/a*?", "app/abc"),
        ("app/\\[a]", "app/[a]"),
    ] {
        let glob = glob_in_directory(directory, "posts/*.md");
        let matcher = globset::Glob::new(&glob).unwrap().compile_matcher();
        assert!(
            matcher.is_match(format!("{directory}/posts/a.md")),
            "{glob}"
        );
        assert!(
            !matcher.is_match(format!("{directory}/posts/a.txt")),
            "{glob}"
        );
        assert!(!matcher.is_match(format!("{twin}/posts/a.md")), "{glob}");
    }
    assert_eq!(
        glob_in_directory("app/web", "[ab]/*.ts"),
        "app/web/[ab]/*.ts"
    );
    assert_eq!(
        glob_below_directory("app/web", "app/web/*.ts"),
        "app/web/*.ts"
    );
    assert_eq!(
        glob_below_directory("app/web", "app/website/*.ts"),
        "app/web/app/website/*.ts"
    );
    assert_eq!(
        glob_below_directory("app/[a]", "app/[a]/*.ts"),
        "app/[[]a[]]/*.ts"
    );
}

#[test]
fn a_glob_keeps_its_directory_as_a_path() {
    let split = |directory: &str, pattern: &str| {
        split_glob_directory(Path::new(directory), pattern)
            .map(|(directory, rest)| (relative_slash_path(Path::new(""), &directory), rest))
    };
    let found = |directory: &str, rest: &str| Some((directory.to_string(), rest.to_string()));
    assert_eq!(split("/r/[a]", "*.md"), found("/r/[a]", "*.md"));
    assert_eq!(split("/r/[a]", "./x/*.md"), found("/r/[a]", "x/*.md"));
    assert_eq!(
        split("/r/[a]/b", "./../../x/[c].md"),
        found("/r", "x/[c].md")
    );
    assert_eq!(split("/r", "../../x"), None);

    let rebase = |base: &str, pattern: &str| rebase_glob(Path::new("/r"), Path::new(base), pattern);
    assert_eq!(rebase("/r", "./src/*.ts"), "src/*.ts");
    assert_eq!(rebase("/r/a/b", "../src/*.ts"), "a/src/*.ts");
    assert_eq!(rebase("/r/[a]/b", "../src/*.ts"), "[[]a[]]/src/*.ts");
    assert_eq!(rebase("/r", "../../x/*.ts"), "../../x/*.ts");
}
