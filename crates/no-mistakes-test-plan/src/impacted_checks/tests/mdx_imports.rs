use super::*;

#[test]
fn mdx_imports_select_impacted_checks() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/mdx-imports"),
    );
    let run = |file: &str| {
        let mut request = args(&[file]);
        request.root = root.clone();
        generate_impacted_checks(&request).expect("generate impacted-checks")
    };
    for file in ["note.jsx", "src/components/badge.astro"] {
        let report = run(file);
        let names: Vec<_> = report.checks.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["render"], "expected render check for {file}");
    }
    let fenced = run("fenced.jsx");
    assert!(
        fenced.checks.is_empty(),
        "fenced.jsx should not select render"
    );
}
