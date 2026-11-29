use super::*;
use crate::test_support::{git_commit_all, git_init, materialize_saved_fixture};

#[test]
fn diff_scope_selects_changed_function_spans() {
    assert_diff_scope("delivery.ts", "", "src/delivery.ts");
}

#[test]
fn diff_scope_selects_deletions_from_a_nested_root() {
    assert_diff_scope("deletion.ts", "src", "delivery.ts");
}

fn assert_diff_scope(fixture_name: &str, subroot: &str, relative: &str) {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/project"));
    git_init(fixture.path());
    git_commit_all(fixture.path(), "base");
    let source = repository
        .join("fixtures/metrics/crap/diff")
        .join(fixture_name);
    let root = fixture.path().join(subroot);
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
    let scope = Selection::prepare(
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
    assert_eq!(names, ["deliveryFee"]);
}
