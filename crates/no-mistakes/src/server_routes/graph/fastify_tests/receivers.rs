use super::{analyze_project, fixture};

#[test]
fn fastify_receiver_helpers_preserve_paths_and_edges() {
    for case in [
        "fastify-helper-auto",
        "fastify-helper-explicit",
        "fastify-helper-opaque",
    ] {
        let report = analyze_project(&fixture(case), None, &[]).unwrap();
        let opaque = case.ends_with("opaque");
        let mut expected = vec!["/users/direct", "/users/nested"];
        if !opaque {
            expected.push("/users/list");
        }
        let paths: Vec<_> = report
            .routes
            .iter()
            .map(|route| route.route.as_str())
            .collect();
        assert_eq!(paths.len(), expected.len(), "{case}: {paths:?}");
        for path in expected {
            assert!(paths.contains(&path), "{case}: {paths:?}");
            assert!(report.edges.iter().any(|edge| edge.to == path));
        }
        assert_eq!(report.diagnostics.len(), usize::from(opaque), "{case}");
        if opaque {
            assert!(report.diagnostics[0]
                .affected_files
                .contains("routes/users/index.js"));
        }
    }
}

#[test]
fn fastify_receiver_omissions_follow_only_the_omitted_branch() {
    for (case, files) in [
        ("fastify-siblings", vec!["app.js", "child.js"]),
        ("fastify-missing-sibling", vec!["app.js"]),
    ] {
        let report = analyze_project(&fixture(case), None, &[]).unwrap();
        let mut routes: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
        routes.sort_unstable();
        assert_eq!(routes, ["/static/list", "/users/list"], "{case}");
        assert_eq!(report.diagnostics.len(), 1);
        let diagnostic = &report.diagnostics[0];
        let omitted: Vec<_> = diagnostic
            .affected_files
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(omitted, files);
        assert!(!diagnostic.message.contains("routes/users"));
        assert!(!diagnostic.message.contains("other.js"));
    }
}

#[test]
fn fastify_receiver_wrapper_requires_a_known_origin() {
    let report = analyze_project(&fixture("fastify-wrapper-barrel"), None, &[]).unwrap();
    let mut routes: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    routes.sort_unstable();
    assert_eq!(routes, ["/admin/list", "/list", "/local", "/named"]);
    assert!(report.diagnostics.is_empty());
    let unknown = analyze_project(&fixture("fastify-wrapper-opaque"), None, &[]).unwrap();
    assert!(unknown.routes.is_empty());
    assert_eq!(unknown.diagnostics.len(), 3);
    assert!(unknown
        .diagnostics
        .iter()
        .any(|d| d.affected_files.len() == 2));
}

#[test]
fn helper_parameters_keep_non_fastify_mounts_and_prefixes() {
    use crate::server_routes::Framework::{Express, Hono, KoaRouter};
    use std::fmt::Write;
    let mut snapshot = String::new();
    for (case, framework, paths) in [
        (
            "express-helper-mount",
            Express,
            vec!["/api/birds", "/saved"],
        ),
        ("koa-helper-prefix", KoaRouter, vec!["/v1/birds"]),
        (
            "hono-helper-mount",
            Hono,
            vec!["/api/birds", "/api/eggs", "/health"],
        ),
    ] {
        let report = analyze_project(&fixture(case), None, &[]).unwrap();
        assert!(report.diagnostics.is_empty(), "{case}");
        let mut actual = Vec::new();
        for route in report.routes {
            assert_eq!(route.framework, framework, "{case}");
            assert!(
                report.edges.iter().any(|edge| edge.to == route.route),
                "{case}"
            );
            actual.push(route.route.clone());
            writeln!(snapshot, "{case} {} {}", route.method, route.route).unwrap();
        }
        actual.sort_unstable();
        assert_eq!(actual, paths, "{case}");
    }
    insta::assert_snapshot!(snapshot);
}

#[test]
fn fastify_path_imports_shadowed_by_a_parameter_or_local_are_unknown() {
    use std::fmt::Write;
    let report = analyze_project(&fixture("fastify-shadow-path"), None, &[]).unwrap();
    assert!(report.routes.is_empty());
    let mut warnings = String::new();
    for diagnostic in report.diagnostics {
        writeln!(
            warnings,
            "{}:{} {}",
            diagnostic.file, diagnostic.line, diagnostic.message
        )
        .unwrap();
    }
    insta::assert_snapshot!(warnings);
}
