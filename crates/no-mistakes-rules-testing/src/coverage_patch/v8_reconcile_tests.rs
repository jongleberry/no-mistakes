use super::{is_ts_or_js_source, reconciled_lines as evaluate};
use crate::test_support::{materialize_saved_fixture, FsSources};
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_rules_quality::coverage_patch::PatchCoverage;
use std::collections::BTreeSet;
use std::path::Path;

fn reconciled_lines(
    root: &Path,
    file: &str,
    added: &BTreeSet<u32>,
    coverage: &PatchCoverage,
    sources: &FsSources,
) -> BTreeSet<u32> {
    let candidates = crate::coverage_patch::shards_omitting_zero_lines(coverage, file, added);
    let path = RepoPath::resolve_os_path(root, file);
    if !is_ts_or_js_source(&path) {
        return BTreeSet::new();
    }
    let Ok(source) = sources.read_path(&path) else {
        return BTreeSet::new();
    };
    no_mistakes_ts_facts::ast::with_program_observed(
        &path,
        source,
        || {},
        |program, source| evaluate(program, source, &candidates),
    )
    .unwrap_or_default()
}

fn fixture_root() -> tempfile::TempDir {
    let saved = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/coverage-patch/fixture/v8-reconcile-patch");
    materialize_saved_fixture(&saved)
}

#[test]
fn reconciles_omitted_imported_property_only_with_strict_ast_and_shard_dominance() {
    let repo = fixture_root();
    let root = repo.path();
    let sources = FsSources::default();

    let mut coverage = PatchCoverage::new(&root.to_string_lossy());
    coverage.add_lcov(
        b"SF:page.mts\nDA:5,2\nDA:6,1\nDA:8,1\nend_of_record\n\
          SF:untaken.mts\nDA:4,1\nDA:6,0\nDA:8,1\nend_of_record\n\
          SF:non-imported.mts\nDA:4,1\nDA:7,1\nend_of_record\n\
          SF:edge-cases.mts\nDA:6,1\nDA:11,1\nDA:16,1\nDA:22,1\nDA:24,1\nDA:30,5\nDA:37,3\n\
          DA:45,2\nDA:51,2\nDA:57,1\nDA:61,1\nDA:65,1\nDA:72,1\nDA:81,1\nDA:88,1\nDA:96,1\nDA:111,1\nend_of_record\n\
          SF:semantic-scope-forms.mts\nDA:9,1\nDA:18,1\nDA:28,1\nDA:35,1\nDA:42,1\nend_of_record\n\
          SF:default-fn.mts\nDA:6,1\nend_of_record\n\
          SF:default-expr.mts\nDA:5,1\nend_of_record\n\
          SF:imports-only.mts\nDA:10,1\nend_of_record\n",
    );
    coverage.add_lcov(
        b"SF:page.mts\nDA:4,0\nDA:5,0\nend_of_record\n\
          SF:untaken.mts\nDA:4,0\nDA:5,0\nDA:6,0\nend_of_record\n\
          SF:non-imported.mts\nDA:4,0\nDA:5,0\nDA:6,0\nDA:7,0\nend_of_record\n\
          SF:edge-cases.mts\nDA:4,0\nDA:5,0\nDA:10,0\nDA:15,0\nDA:20,0\nDA:28,0\nDA:35,0\n\
          DA:44,0\nDA:50,0\nDA:56,0\nDA:60,0\nDA:64,0\nDA:71,0\nDA:76,0\nDA:80,0\nDA:86,0\nDA:95,0\nDA:104,0\nend_of_record\n\
          SF:semantic-scope-forms.mts\nDA:8,0\nDA:17,0\nDA:27,0\nDA:34,0\nDA:41,0\nend_of_record\n\
          SF:default-fn.mts\nDA:3,0\nend_of_record\n\
          SF:default-expr.mts\nDA:3,0\nend_of_record\n\
          SF:imports-only.mts\nDA:6,0\nDA:7,0\nend_of_record\n\
          SF:types.d.ts\nDA:1,0\nend_of_record\n\
          SF:no-value-imports.mts\nDA:3,0\nend_of_record\n\
          SF:foo.rs\nDA:1,0\nend_of_record\n\
          SF:missing.mts\nDA:1,0\nend_of_record\n",
    );

    assert_eq!(
        reconciled_lines(
            root,
            "page.mts",
            &BTreeSet::from([4, 5, 6, 8]),
            &coverage,
            &sources
        ),
        BTreeSet::from([4])
    );
    assert!(reconciled_lines(
        root,
        "untaken.mts",
        &BTreeSet::from([4, 5, 6, 8]),
        &coverage,
        &sources
    )
    .is_empty());
    assert!(reconciled_lines(
        root,
        "non-imported.mts",
        &BTreeSet::from([4, 5, 6, 7]),
        &coverage,
        &sources
    )
    .is_empty());
    assert_eq!(
        reconciled_lines(
            root,
            "edge-cases.mts",
            &BTreeSet::from([
                4, 5, 10, 15, 20, 28, 35, 44, 50, 56, 60, 64, 71, 76, 80, 86, 95, 104
            ]),
            &coverage,
            &sources
        ),
        BTreeSet::from([4, 5, 20, 95, 104])
    );
    assert_eq!(
        reconciled_lines(
            root,
            "semantic-scope-forms.mts",
            &BTreeSet::from([8, 9, 17, 18, 27, 28, 34, 35, 41, 42]),
            &coverage,
            &sources
        ),
        BTreeSet::from([41])
    );
    assert!(reconciled_lines(
        root,
        "default-fn.mts",
        &BTreeSet::from([3]),
        &coverage,
        &sources
    )
    .is_empty());
    assert_eq!(
        reconciled_lines(
            root,
            "default-expr.mts",
            &BTreeSet::from([3]),
            &coverage,
            &sources
        ),
        BTreeSet::from([3])
    );
    assert_eq!(
        reconciled_lines(
            root,
            "imports-only.mts",
            &BTreeSet::from([6, 7]),
            &coverage,
            &sources
        ),
        BTreeSet::from([6, 7])
    );
    for skipped in [
        "types.d.ts",
        "no-value-imports.mts",
        "foo.rs",
        "missing.mts",
    ] {
        assert!(
            reconciled_lines(root, skipped, &BTreeSet::from([1, 3]), &coverage, &sources)
                .is_empty(),
            "expected {skipped} not to reconcile"
        );
    }

    let mut single_shard = PatchCoverage::new(&root.to_string_lossy());
    single_shard.add_lcov(b"SF:page.mts\nDA:4,0\nDA:5,2\nend_of_record\n");
    assert!(reconciled_lines(
        root,
        "page.mts",
        &BTreeSet::from([4, 5]),
        &single_shard,
        &sources
    )
    .is_empty());
}
