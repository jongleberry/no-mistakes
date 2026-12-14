use no_mistakes_rules_quality::crap::{CompiledCrapOptions, CrapScope};
use std::path::Path;

fn options_fixture(name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/metrics/crap/options");
    std::fs::read_to_string(root.join(name)).unwrap()
}

#[test]
fn compiles_file_scope_and_deduplicates_coverage_inputs() {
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
