use super::*;

const REPORT_TYPES: &[&str] = &[
    "symbols",
    "flow",
    "effects",
    "rscCallers",
    "importUsages",
    "queueEdges",
    "queueRelated",
    "queueCheck",
    "serverRoutes",
    "serverRouteList",
    "serverRouteEdges",
    "serverRouteRelated",
    "serverContracts",
    "reactAnalyze",
    "reactCheck",
    "playwrightCheck",
    "playwrightEdges",
    "playwrightRelated",
    "playwrightTests",
    "check",
    "importers",
    "exportsOf",
    "deadExports",
    "callSites",
    "resolveCheck",
    "fetches",
    "dataPw",
    "registryExtension",
    "testsAudit",
    "testsPlan",
    "testsImpact",
    "testsTargets",
    "testsWhy",
    "testsComment",
    "testsGraph",
    "testsGraphMermaid",
    "lockfileDiff",
    "ciImpact",
    "ciEnv",
    "ciTopology",
    "impactedChecks",
    "infraResourceRefs",
    "infraOutputs",
    "infraTestFor",
    "swiftImporters",
    "swiftTestTargets",
    "validateMermaidMarkdown",
];

#[test]
fn analyze_project_dispatches_all_domain_report_types() {
    for &report_type in REPORT_TYPES {
        let result = analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": fixture_root("simple"),
                "reports": [{
                    "type": report_type,
                    "id": report_type,
                    "files": ["a.mts"]
                }]
            })
            .to_string(),
        ));
        if let Err(error) = result {
            assert!(
                !error.reason.contains("unknown analyzeProject report type"),
                "{report_type} should be recognized"
            );
        }
    }
}

#[test]
fn analyze_project_swift_queries_reject_mistyped_files() {
    let root = fixture_root("swift-test-plan");
    for report_type in ["swiftImporters", "swiftTestTargets"] {
        let error = analyze_project_json_impl(json!({
            "root": root,
            "reports": [{"type": report_type, "file": "swift-clients/core/Sources/None.swift"}]
        }))
        .unwrap_err();
        assert!(error.reason.contains("not a file"), "{error}");
        let clean = analyze_project_json_impl(json!({
            "root": root,
            "reports": [{"type": report_type, "file": "swift-clients/core/Sources/ExampleAPI/Endpoint.swift"}]
        }));
        assert!(clean.is_ok(), "{report_type}: {clean:?}");
    }
}

#[test]
fn analyze_project_infra_queries_reject_mistyped_inputs() {
    let root = fixture_root("terraform-basic");
    for (report_type, field, value) in [
        ("infraOutputs", "moduleDir", "infra/modules/missing"),
        ("infraTestFor", "tfFile", "infra/envs/prod/missing.tf"),
        ("infraResourceRefs", "address", "aws_route53_record.typo"),
    ] {
        let error = analyze_project_json_impl(json!({
            "root": root,
            "reports": [{"type": report_type, field: value}]
        })).unwrap_err();
        assert!(error.reason.contains("invalid") || error.reason.contains("unknown"), "{error}");
    }
}

fn scoped_project() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/gitignore/analyze-project-batch-independence"),
    )
}

#[test]
fn request_level_scope_options_never_reject_a_report() {
    let other_types = [
        "dependencies",
        "dependents",
        "related",
        "queues",
        "reactUsages",
        "resolveCheckDependencies",
        "sqlRelations",
        "stringLiterals",
        "staticCallProperties",
    ];
    for report_type in REPORT_TYPES.iter().chain(&other_types) {
        let result = analyze_project_json_impl(json!({
            "root": scoped_project(),
            "tsconfig": "tsconfig.json",
            "config": "no-rules.yml",
            "reports": [{ "type": report_type }]
        }));
        if let Err(error) = result {
            assert!(
                !error.reason.contains("unknown field")
                    && !error.reason.contains("does not accept option"),
                "{report_type}: {error}"
            );
        }
    }
}

#[test]
fn request_level_options_reach_tests_targets_and_registry_extension() {
    let root = scoped_project();
    for report in [
        json!({ "type": "testsTargets", "framework": "vitest", "files": ["src/direct.test.ts"] }),
        json!({ "type": "registryExtension", "registryFile": "src/direct.ts" }),
    ] {
        let run = |options: Value| {
            analyze_project_json_impl(options).unwrap_or_else(|error| panic!("{report}: {error}"))
        };
        let shared = run(json!({
            "root": root, "tsconfig": "tsconfig.json", "config": "no-rules.yml",
            "reports": [report]
        }));
        let plain = run(json!({ "root": root, "reports": [report] }));
        assert_eq!(shared, plain);
    }
}
