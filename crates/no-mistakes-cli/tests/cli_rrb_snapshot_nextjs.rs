use super::check_json_case::case;
use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_with_env};

type Case = (&'static str, std::path::PathBuf, std::path::PathBuf);

fn c(label: &'static str, dir: &str, config: &str) -> Case {
    case(label, &format!("test-cases/{dir}"), config)
}

fn redirect(label: &'static str, scenario: &str, config: &str) -> Case {
    let dir = format!("rules/nextjs-redirect-destinations/fixture/{scenario}");
    c(label, &dir, config)
}

#[test]
fn nextjs_no_api_routes_json_matches_snapshot() {
    assert_saved_fixture(
        "nextjs_no_api_routes",
        &[c(
            "fail",
            "codebase-analysis/no-nextjs-api-routes/fixture",
            "../../../rules/nextjs-no-api-routes/config/nextjs_no_api_routes_fails_for_app_and_pages_routes.yml",
        )],
    );
}

#[test]
fn nextjs_no_caching_json_matches_snapshot() {
    let effort = "rules/nextjs-no-caching/fixture/effort-low";
    assert_saved_fixture(
        "nextjs_no_caching",
        &[
            c(
                "fail",
                "codebase-analysis/no-nextjs-caching/fixture",
                "../../../rules/nextjs-no-caching/config/nextjs_no_caching_fails_for_cache_features.yml",
            ),
            c("report", effort, "report.yml"),
            c("typed", "rules/nextjs-no-caching/cedar", ".no-mistakes.yml"),
            c("typed_low", "rules/nextjs-no-caching/cedar", "low.yml"),
            c(
                "spread_order",
                "rules/nextjs-no-caching/spread-order",
                ".no-mistakes.yml",
            ),
            c(
                "spread_order_advise",
                "rules/nextjs-no-caching/spread-order",
                "advise.yml",
            ),
            c(
                "spread_order_ignore",
                "rules/nextjs-no-caching/spread-order",
                "ignore.yml",
            ),
            c(
                "spread_order_low",
                "rules/nextjs-no-caching/spread-order",
                "low.yml",
            ),
            c("advise", effort, "advise.yml"),
            c("ignore", effort, "ignore.yml"),
        ],
    );
}

#[test]
fn nextjs_redirect_destinations_json_matches_snapshot() {
    let max = ".no-mistakes.yml";
    assert_saved_fixture(
        "nextjs_redirect_destinations",
        &[
            redirect("pass", "pass", max),
            redirect("invalid_byte_trivia", "entry-invalid-byte-trivia", max),
            redirect(
                "invalid_byte_trivia_low",
                "entry-invalid-byte-trivia",
                ".no-mistakes-low.yml",
            ),
            redirect("missing", "fail-missing", max),
            redirect("missing_low", "fail-missing", ".no-mistakes-low.yml"),
            redirect("rewrite_fail", "rewrite-fail", max),
            redirect("repeated_destination", "repeated-destination", max),
            redirect("extractor", "fail-extractor", max),
            redirect("reexport", "fail-reexport", max),
            redirect("skip_private", "skip-private", max),
            redirect("tuples_fail", "static-tuples-fail", max),
            redirect("tuples_pass", "static-tuples-pass", max),
            redirect("disable_file", "disable-file", max),
            redirect("dynamic", "dynamic", max),
            redirect("non_string", "dest-non-string", max),
            redirect(
                "non_string_advise",
                "dest-non-string",
                ".no-mistakes-low-advise.yml",
            ),
            redirect(
                "non_string_ignore",
                "dest-non-string",
                ".no-mistakes-low-ignore.yml",
            ),
            redirect("mixed", "mixed-literal-unanalyzable", max),
            redirect(
                "mixed_low_report",
                "mixed-literal-unanalyzable",
                ".no-mistakes-low-report.yml",
            ),
            redirect(
                "alias_low_advise",
                "low-path-alias",
                ".no-mistakes-low-advise.yml",
            ),
        ],
    );
}

#[test]
fn server_route_client_boundary_json_matches_snapshot() {
    let fail = "rules/server-route-client-boundary/fixture/fail";
    let inputs = "rules/file-input-analysis/fixture";
    assert_saved_fixture(
        "server_route_client_boundary",
        &[
            c("fail", fail, "check-config.yml"),
            c("boundary_only", fail, "boundary-only.no-mistakes.yml"),
            c(
                "global_fetch",
                "rules/server-route-client-boundary/fixture/global-fetch",
                ".no-mistakes.yml",
            ),
            c(
                "global_fetch_constructors",
                "rules/server-route-client-boundary/fixture/global-fetch-constructors",
                ".no-mistakes.yml",
            ),
            c(
                "express_middleware",
                "rules/server-route-client-boundary/fixture/express-middleware",
                ".no-mistakes.yml",
            ),
            c(
                "express_chain",
                "rules/server-route-client-boundary/fixture/express-chain",
                ".no-mistakes.yml",
            ),
            c(
                "typed_client",
                "rules/server-route-client-boundary/fixture/typed-client",
                ".no-mistakes.yml",
            ),
            c("plain_config", fail, "no-mistakes.yml"),
            c(
                "pass",
                "rules/server-route-client-boundary/fixture/pass",
                "check-config.yml",
            ),
            c(
                "non_source_files",
                "rules/server-route-client-boundary/fixture/non-source-project-files",
                ".no-mistakes.yml",
            ),
            c(
                "suppression",
                "rules/server-route-client-boundary/fixture/suppression",
                "../fail/boundary-only.no-mistakes.yml",
            ),
            c(
                "disable_file",
                "rules/server-route-client-boundary/fixture/disable-file",
                "../fail/boundary-only.no-mistakes.yml",
            ),
            c(
                "input_report",
                inputs,
                "server-route-client-boundary-report.yml",
            ),
            c(
                "input_advise",
                inputs,
                "server-route-client-boundary-advise.yml",
            ),
            c(
                "input_ignore",
                inputs,
                "server-route-client-boundary-ignore.yml",
            ),
        ],
    );
}

#[test]
fn server_route_client_boundary_native_json_matches_snapshot() {
    let native = "rules/server-route-client-boundary/native";
    assert_saved_fixture_with_env(
        "server_route_client_boundary_native",
        &[
            c("default", native, "default.yml"),
            c("opt_out", native, "opt-out.yml"),
            c("broken", native, "broken.yml"),
            c(
                "factory_owners",
                "rules/server-route-client-boundary/factory-owners",
                "default.yml",
            ),
            c(
                "ordinary",
                "rules/server-route-client-boundary/ordinary",
                "default.yml",
            ),
            c(
                "types",
                "rules/server-route-client-boundary/receiver-types",
                "default.yml",
            ),
            c(
                "diagnostics",
                "rules/server-route-client-boundary/diagnostics",
                "default.yml",
            ),
            c(
                "factory",
                "rules/server-route-client-boundary/factory",
                "default.yml",
            ),
            c(
                "wrappers_and_scopes",
                "rules/server-route-client-boundary/wrappers-and-scopes",
                "default.yml",
            ),
        ],
        &[("PATH", "")],
    );
}

#[test]
fn server_route_client_boundary_dotnet_unreadable_projects_json_matches_snapshot() {
    let dir = "rules/server-route-client-boundary/dotnet-unreadable-projects";
    let props = "rules/server-route-client-boundary/dotnet-broken-build-props";
    assert_saved_fixture_with_env(
        "server_route_client_boundary_dotnet_unreadable_projects",
        &[
            c("clean", dir, "clean.yml"),
            c("no_dotnet", dir, "no-dotnet.yml"),
            c("missing", dir, "missing.yml"),
            c("unreadable", dir, "unreadable.yml"),
            c("invalid", dir, "invalid.yml"),
            c("unrecognized", dir, "unrecognized.yml"),
            c("solution_missing", dir, "solution-missing.yml"),
            c("narrow_excludes", dir, "narrow-excludes.yml"),
            c("narrow_projects", dir, "narrow-projects.yml"),
            c("narrow_include", dir, "narrow-include.yml"),
            c("forbidden_dependencies", dir, "forbidden-dependencies.yml"),
            c("storybook_filter", dir, "storybook-filter.yml"),
            c("broken_build_props", props, "check.yml"),
            c("broken_build_props_single", props, "single.yml"),
        ],
        &[("PATH", "")],
    );
}

#[test]
fn nextjs_fact_eligibility_json_matches_snapshot() {
    let base = "codebase-analysis/nextjs-fact-eligibility/fixture";
    assert_saved_fixture(
        "nextjs_fact_eligibility",
        &[
            c(
                "combined",
                &format!("{base}/minimal"),
                "../../config/combined.yml",
            ),
            c(
                "cache_only",
                &format!("{base}/minimal"),
                "../../config/cache-only.yml",
            ),
            c(
                "explicit_include",
                &format!("{base}/minimal"),
                "../../config/include.yml",
            ),
            c(
                "combined_low",
                &format!("{base}/minimal"),
                "../../config/combined-low.yml",
            ),
            c(
                "mixed_max",
                &format!("{base}/mixed"),
                "../../config/mixed.yml",
            ),
            c(
                "mixed_low",
                &format!("{base}/mixed"),
                "../../config/mixed-low.yml",
            ),
            c(
                "storybook",
                &format!("{base}/mixed"),
                "../../config/storybook.yml",
            ),
            c(
                "api_only",
                &format!("{base}/mixed"),
                "../../config/api-only.yml",
            ),
            c(
                "api_dependencies",
                &format!("{base}/mixed"),
                "../../config/api-dependencies.yml",
            ),
        ],
    );
}

#[test]
fn nextjs_no_interrupt_below_loading_json_matches_snapshot() {
    assert_saved_fixture(
        "nextjs_no_interrupt_below_loading",
        &[
            c("routes", "nextjs-no-interrupt-below-loading", "check.yml"),
            c(
                "nested",
                "nextjs-no-interrupt-below-loading-nested",
                "check.yml",
            ),
        ],
    );
}

#[test]
fn nextjs_no_interrupt_below_loading_partial_snapshot() {
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "nextjs_no_interrupt_below_loading_partial",
        &[c(
            "partial",
            "nextjs-no-interrupt-below-loading-partial",
            "check.yml",
        )],
        &[],
        &[],
    );
    let incomplete = &reports["partial"]["report"]["incomplete"];
    let files: Vec<&str> = incomplete
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        vec![
            "web/broken-default-reexport.tsx",
            "web/broken-jsx.tsx",
            "web/broken-nested-jsx.tsx",
            "web/broken-reexport.tsx",
            "web/broken-reexported-jsx.tsx",
            "web/broken-star-jsx.tsx",
            "web/broken.ts",
        ],
        "{incomplete}"
    );
    assert!(incomplete
        .as_array()
        .unwrap()
        .iter()
        .all(|entry| entry["consumer"] == "nextjs-no-interrupt-below-loading"));
}

#[test]
fn nextjs_no_interrupt_below_loading_factory_snapshot() {
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "nextjs_no_interrupt_below_loading_factory",
        &[
            c(
                "factory",
                "nextjs-no-interrupt-below-loading-factory",
                "check.yml",
            ),
            c(
                "factory_with_value_imports",
                "nextjs-no-interrupt-below-loading-factory",
                "check-with-value-imports.yml",
            ),
        ],
        &[],
        &["--include-suppressed"],
    );
    let expected = vec![
        "web/app/account/page.tsx",
        "web/app/aliased-factory/page.tsx",
        "web/app/copied-before-reassignment/page.tsx",
        "web/app/imported-aliased-factory/page.tsx",
        "web/app/imported-factory/page.tsx",
        "web/app/local-alias-imported-factory/page.tsx",
        "web/app/reexport-factory/page.tsx",
        "web/app/stable-let-factory/page.tsx",
    ];
    for key in ["factory", "factory_with_value_imports"] {
        let incomplete = reports[key]["report"]["incomplete"].as_array().unwrap();
        let files: Vec<_> = incomplete
            .iter()
            .map(|entry| entry["file"].as_str().unwrap())
            .collect();
        assert_eq!(files, expected, "case {key}");
        for entry in incomplete {
            assert!(entry["message"].as_str().unwrap().contains("makePage"));
        }
    }
    let suppressed = &reports["factory"]["report"]["suppressed"];
    assert_eq!(suppressed.as_array().unwrap().len(), 2);
    assert_eq!(suppressed[0]["domain"], "incomplete");
    assert_eq!(suppressed[0]["rule"], "nextjs-no-interrupt-below-loading");
    assert_eq!(suppressed[0]["file"], "web/app/disabled/page.tsx");
    assert_eq!(suppressed[1]["file"], "web/app/suppressed/page.tsx");
    assert_eq!(suppressed[0]["directive"]["kind"], "file");
}
