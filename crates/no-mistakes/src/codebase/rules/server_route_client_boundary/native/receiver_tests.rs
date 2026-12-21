use super::extract_native;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/server-route-client-boundary/receivers"),
    )
}

#[test]
fn receiver_evidence_is_scoped_to_the_binding_and_project() {
    let root = root();
    let config = crate::config::v2::load_v2_config(&root, Some(&root.join("default.yml")))
        .expect("load receiver configuration");
    let findings = super::super::super::check(&root, &config).expect("check receiver fixtures");
    let mut files: Vec<_> = findings
        .iter()
        .map(|finding| finding.file.as_str())
        .collect();
    files.sort_unstable();
    assert_eq!(
        files,
        [
            "Api/Chained.cs",
            "Api/Inherited.cs",
            "Api/Nested.cs",
            "Api/Partial.cs",
            "Api/Property.cs",
            "Api/Router.cs",
            "Project/Controller.cs",
            "Props/Controller.cs",
            "Swift/Sources/Api/Choice.swift",
            "Swift/Sources/Api/Closure.swift",
            "Swift/Sources/Api/Fallback.swift",
            "Swift/Sources/Api/Init.swift",
            "Swift/Sources/Api/Unknown.swift",
        ]
    );
}

#[test]
fn swift_result_expressions_preserve_both_receiver_types() {
    for name in ["Choice", "Closure", "Fallback", "Init", "Unknown"] {
        let file = root().join(format!("Swift/Sources/Api/{name}.swift"));
        let source = std::fs::read_to_string(&file).unwrap();
        let (facts, error) = extract_native(&file, &source);
        assert!(facts.has_server_route_shape, "{name}: {error:?}");
        if name == "Unknown" {
            assert!(facts.client_call_lines.is_empty());
            assert_eq!(
                error.as_deref(),
                Some("unresolved Swift HTTP client at line 7")
            );
        } else {
            assert_eq!(error, None, "{name}");
            assert_eq!(facts.client_call_lines, [7], "{name}");
        }
    }
}
