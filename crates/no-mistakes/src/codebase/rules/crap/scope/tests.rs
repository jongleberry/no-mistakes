use super::*;
use crate::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use git2::Repository;
use std::collections::BTreeMap;

fn changed_lines(
    root: &Path,
    base: &str,
    paths: &[PathBuf],
) -> Result<BTreeMap<String, ChangedLines>> {
    super::changed_lines(
        &super::super::super::source_store_for_files(&[]),
        root,
        base,
        paths,
    )
}

#[test]
fn diff_scope_selects_changed_function_spans() {
    assert_diff_scope("delivery.ts", "", "src/delivery.ts", None, &["deliveryFee"]);
}

#[test]
fn diff_scope_selects_deletions_from_a_nested_root() {
    assert_diff_scope("deletion.ts", "src", "delivery.ts", None, &["deliveryFee"]);
}

#[test]
fn diff_scope_excludes_the_neighbor_of_a_deleted_function() {
    assert_diff_scope("removed-function.ts", "", "src/delivery.ts", None, &[]);
}

#[test]
fn diff_scope_excludes_the_first_function_after_a_leading_deletion() {
    assert_diff_scope(
        "removed-function.ts",
        "",
        "src/delivery.ts",
        Some("leading-comment.ts"),
        &[],
    );
}

#[test]
fn diff_scope_rejects_an_unknown_base() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/project"));
    git_init(fixture.path());
    git_commit_all(fixture.path(), "base");
    let root = fixture.path();
    let error = changed_lines(root, "missing-base", &[root.join("src/delivery.ts")])
        .err()
        .expect("unknown base must fail");
    assert_eq!(error.to_string(), "resolve CRAP diff base");
    assert!(changed_lines(root, "HEAD", &[]).unwrap().is_empty());
}

fn assert_diff_scope(
    fixture_name: &str,
    subroot: &str,
    relative: &str,
    initial: Option<&str>,
    expected: &[&str],
) {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/project"));
    let scenarios = repository.join("fixtures/metrics/crap/diff");
    let root = fixture.path().join(subroot);
    if let Some(initial) = initial {
        std::fs::copy(scenarios.join(initial), root.join(relative)).unwrap();
    }
    git_init(fixture.path());
    git_commit_all(fixture.path(), "base");
    let source = scenarios.join(fixture_name);
    std::fs::copy(&source, root.join(relative)).unwrap();
    let text = std::fs::read_to_string(source).unwrap();
    let allocator = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&allocator, &text, oxc_span::SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let functions = no_mistakes_metrics::collect_ts_complexity(
        &parsed.program,
        &text,
        relative,
        no_mistakes_metrics::ComplexityOptions::default(),
    );
    let scope = Selection::prepare(&super::super::super::source_store_for_files(&[]), 
        &root,
        &CrapScope::Diff {
            base: "HEAD".to_owned(),
        },
        &[root.join(relative)],
    )
    .unwrap();
    assert!(scope.includes_file(relative));
    let names = functions
        .iter()
        .filter(|function| scope.includes(function))
        .map(|function| function.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, expected);
}

#[test]
fn diff_scope_handles_deleted_files_and_rejects_targets_outside_root() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/project"));
    git_init(fixture.path());
    git_commit_all(fixture.path(), "base");
    let root = fixture.path().join("src");
    let target = root.join("delivery.ts");
    std::fs::remove_file(&target).unwrap();
    assert!(changed_lines(&root, "HEAD", &[target]).unwrap().is_empty());
    let error = changed_lines(&root, "HEAD", &[fixture.path().join("other.ts")])
        .err()
        .expect("a path outside the selected root must fail");
    assert_eq!(error.to_string(), "CRAP diff target is outside its root");
}

fn options_fixture(name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/metrics/crap/options");
    std::fs::read_to_string(root.join(name)).unwrap()
}

#[test]
fn compiles_file_scope_and_deduplicates_coverage_inputs() {
    use no_mistakes_rules_quality::crap::CompiledCrapOptions;

    let raw = serde_json::from_str(&options_fixture("file-scope.json")).unwrap();
    let compiled = CompiledCrapOptions::compile(raw).unwrap();
    let CrapScope::File { paths } = compiled.scope else {
        panic!("expected file scope");
    };
    assert_eq!(paths, ["src/delivery.ts"]);
    assert_eq!(compiled.lcov_files, ["first.lcov", "second.lcov"]);
}

#[test]
fn rejects_invalid_scope_and_coverage_paths() {
    use no_mistakes_rules_quality::crap::CompiledCrapOptions;

    for (file, option) in [
        ("empty-diff-base.json", "diff base"),
        ("invalid-lcov-path.json", "options.lcovFiles"),
        ("invalid-scope-path.json", "options.scope.paths"),
    ] {
        let raw = serde_json::from_str(&options_fixture(file)).unwrap();
        let error = CompiledCrapOptions::compile(raw)
            .err()
            .expect("invalid options must fail");
        assert!(error.to_string().contains(option), "{error:#}");
    }
}

#[test]
fn diff_scope_requires_a_repository_and_a_commit() {
    use no_mistakes_rules_quality::crap::CompiledCrapOptions;

    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/project"));
    let root = fixture.path();
    let raw = serde_json::from_str(&options_fixture("diff-scope.json")).unwrap();
    let compiled = CompiledCrapOptions::compile(raw).unwrap();
    let target = root.join("src/delivery.ts");
    let paths = [target];
    let error = Selection::prepare(&super::super::super::source_store_for_files(&[]), root, &compiled.scope, &paths)
        .err()
        .expect("directory without a Git repository must fail");
    assert_eq!(error.to_string(), "open repository for CRAP diff scope");
    git_init(root);
    let error = Selection::prepare(&super::super::super::source_store_for_files(&[]), root, &compiled.scope, &paths)
        .err()
        .expect("repository without a base commit must fail");
    assert_eq!(error.to_string(), "resolve CRAP diff base");
}

#[test]
fn standalone_crap_check_reports_the_fixture_function() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/crap/fixture/project")
        .canonicalize()
        .unwrap();
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let findings =
        super::super::check_with_files(&root, &config, &[root.join("src/delivery.ts")]).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("deliveryFee"));
    assert_eq!(findings[0].line, 1);
}

#[test]
fn diff_scope_requires_a_worktree_and_commit_refs() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/project"));
    let bare = tempfile::tempdir().unwrap();
    Repository::init_bare(bare.path()).unwrap();
    let error = changed_lines(bare.path(), "HEAD", &[bare.path().join("delivery.ts")])
        .err()
        .unwrap();
    assert_eq!(error.to_string(), "CRAP diff scope requires a Git worktree");

    let root = fixture.path();
    git_init(root);
    git_commit_all(root, "base");
    let paths = [root.join("src/delivery.ts")];
    let error = changed_lines(root, "HEAD:src/delivery.ts", &paths)
        .err()
        .unwrap();
    assert!(error.downcast_ref::<git2::Error>().is_some(), "{error:#}");

    let repo = Repository::open(root).unwrap();
    let base = repo.head().unwrap().target().unwrap().to_string();
    repo.set_head("refs/heads/unborn").unwrap();
    let error = changed_lines(root, &base, &paths).err().unwrap();
    let git_error = error.downcast_ref::<git2::Error>().unwrap();
    assert_eq!(git_error.code(), git2::ErrorCode::UnbornBranch);
}

#[test]
fn opaque_macro_diagnostic_follows_its_enclosing_function_in_diff_scope() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/coverage-paths"));
    let root = fixture.path();
    let files = [root.join("src/opaque.rs")];
    let scenarios = repository.join("fixtures/metrics/crap/diff");
    std::fs::copy(scenarios.join("opaque-base.rs"), &files[0]).unwrap();
    git_init(root);
    git_commit_all(root, "base");
    let config =
        crate::config::v2::load_v2_config(root, Some(&root.join("opaque-diff.yml"))).unwrap();
    for (scenario, expected) in [
        ("opaque-changed-neighbor.rs", 0),
        ("opaque-changed-owner.rs", 1),
    ] {
        std::fs::copy(scenarios.join(scenario), &files[0]).unwrap();
        let findings = super::super::check_with_files(root, &config, &files).unwrap();
        assert_eq!(
            findings
                .iter()
                .filter(|finding| finding.message.contains("could not analyze Rust macro"))
                .count(),
            expected,
            "{findings:#?}"
        );
    }
}

#[test]
fn diff_scope_keeps_a_parse_diagnostic_for_changed_typescript() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/coverage-paths"));
    let root = fixture.path();
    let path = root.join("src/before.ts");
    git_init(root);
    git_commit_all(root, "base");
    std::fs::copy(
        repository.join("fixtures/metrics/crap/diff/unparseable-delivery.ts"),
        &path,
    )
    .unwrap();
    let config =
        crate::config::v2::load_v2_config(root, Some(&root.join("opaque-diff.yml"))).unwrap();
    let findings = super::super::check_with_files(root, &config, &[path]).unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].file, "src/before.ts");
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
}
