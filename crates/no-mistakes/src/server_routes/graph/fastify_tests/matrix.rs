use super::{analyze_project, fixture};
use crate::test_support::{materialize_saved_fixture, materialize_saved_fixture_into};
use std::fmt::Write;

#[test]
fn fastify_registration_matrix() {
    let base = fixture("fastify-matrix");
    let rows = std::fs::read_to_string(base.join("rows.tsv")).unwrap();
    let mut snapshot = String::new();
    for line in rows.lines() {
        let columns: Vec<_> = line.split('\t').collect();
        let [id, app, plugin, served] = columns.as_slice() else {
            panic!("invalid matrix row {line}");
        };
        let root = materialize_saved_fixture(&base.join(app));
        let mut root = materialize_saved_fixture_into(&base.join(plugin), root);
        let wrapper = id.as_bytes()[6];
        if matches!(wrapper, b'I' | b'C') {
            root = materialize_saved_fixture_into(
                &base.join(format!("wrapper-{}", char::from(wrapper))),
                root,
            );
        }
        let report = analyze_project(root.path(), None, &[]).unwrap();
        let mut paths: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
        paths.sort_unstable();
        // Fastify ignores a prefix passed directly to a non-encapsulated plugin.
        let dynamic = id.as_bytes()[2] == b'D' && !(id.starts_with('E') && wrapper == b'P');
        let opaque = matches!(wrapper, b'I' | b'C');
        let expected = if dynamic || opaque { "" } else { *served };
        assert_eq!(paths.join(","), expected, "{id}");
        let unplaced = id.as_bytes()[3] != b'F' && id.as_bytes()[4] != b'P';
        assert_eq!(
            report.diagnostics.is_empty(),
            !(dynamic || opaque || unplaced),
            "{id}"
        );
        writeln!(
            snapshot,
            "{id} [{}] warnings={}",
            paths.join(","),
            report.diagnostics.len()
        )
        .unwrap();
    }
    assert_eq!(rows.lines().count(), 648);
    insta::assert_snapshot!(snapshot);
}

#[test]
fn fastify_factory_arguments_are_not_plugin_targets() {
    let report = analyze_project(&fixture("fastify-factories"), None, &[]).unwrap();
    let paths: Vec<_> = report
        .routes
        .iter()
        .map(|route| route.raw_path.as_str())
        .collect();
    assert_eq!(paths, ["/independent"]);
    let mut warnings = String::new();
    for diagnostic in report.diagnostics {
        assert!(!diagnostic.affected_files.contains("config.js"));
        writeln!(
            warnings,
            "{}:{} {}",
            diagnostic.file, diagnostic.line, diagnostic.message
        )
        .unwrap();
    }
    insta::assert_snapshot!(warnings);
}

#[test]
fn fastify_inner_declarations_own_their_routes_and_registrations() {
    let report = analyze_project(&fixture("fastify-shadow"), None, &[]).unwrap();
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.raw_path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "/outer",
            "/v1/helper",
            "/v1/local/plugin",
            "/v1/nested/deep",
            "/v1/object",
        ]
    );
    assert_eq!(report.diagnostics.len(), 1);
    assert!(report.diagnostics[0].message.contains("register prefix"));
}
