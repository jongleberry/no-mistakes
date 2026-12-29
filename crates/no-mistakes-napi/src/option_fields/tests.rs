use super::{reject_unread, reject_unread_in_report, SharedOptionsFunction};
use serde_json::{json, Value};
use std::path::PathBuf;

type Api = fn(Value) -> napi::Result<String>;

fn root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/node-api/option-effects/fixture"),
    )
}

fn with(mut options: Value, extra: &Value) -> Value {
    let fields = extra.as_object().unwrap().clone();
    options.as_object_mut().unwrap().extend(fields);
    options
}

/// The call on its own.
fn alone(function: Api, options: &Value) -> Result<Value, String> {
    function(with(json!({"root": root()}), options))
        .map(|text| serde_json::from_str(&text).unwrap())
        .map_err(|error| error.reason.to_string())
}

/// The same options as one report, beside shared options that it may not read itself.
fn batched(name: &str, options: &Value, shared: &Value) -> Result<Value, String> {
    let report = with(json!({"type": name}), options);
    let request = with(json!({"root": root(), "reports": [report]}), shared);
    crate::analyze_project::analyze_project_json_impl(request)
        .map(|text| serde_json::from_str::<Value>(&text).unwrap()["reports"][0]["result"].clone())
        .map_err(|error| error.reason.to_string())
}

fn queue_and_server_calls() -> [(&'static str, Api, Value); 9] {
    [
        ("queues", crate::queues_json_impl, json!({})),
        ("queueEdges", crate::queue_edges_json_impl, json!({})),
        (
            "queueRelated",
            crate::queue_related_json_impl,
            json!({"files": ["api/queue.ts"]}),
        ),
        ("queueCheck", crate::queue_check_json_impl, json!({})),
        ("serverRoutes", crate::server_routes_json_impl, json!({})),
        (
            "serverRouteList",
            crate::server_route_list_json_impl,
            json!({}),
        ),
        (
            "serverRouteEdges",
            crate::server_route_edges_json_impl,
            json!({}),
        ),
        (
            "serverRouteRelated",
            crate::server_route_related_json_impl,
            json!({"files": ["admin/server.ts"]}),
        ),
        (
            "serverContracts",
            crate::server_contracts_json_impl,
            json!({}),
        ),
    ]
}

#[test]
fn config_selects_the_same_analysis_alone_and_in_a_batch() {
    let explicit = json!({"config": "explicit.yml"});
    for (name, function, options) in queue_and_server_calls() {
        let selected = alone(function, &with(options.clone(), &explicit)).unwrap();
        let default = alone(function, &options).unwrap();
        assert_ne!(selected, default, "{name} must read the config");
        let shared = batched(name, &options, &explicit).unwrap();
        assert_eq!(shared, selected, "{name} with a shared config");
        let own = batched(name, &with(options.clone(), &explicit), &json!({})).unwrap();
        assert_eq!(own, selected, "{name} with its own config");
        assert_eq!(batched(name, &options, &json!({})).unwrap(), default);

        let missing = with(options, &json!({"config": "no-such.yml"}));
        let error = alone(function, &missing).unwrap_err();
        assert!(error.contains("config file does not exist"), "{error}");
    }
}

#[test]
fn files_and_the_older_name_of_the_same_input_are_joined() {
    let queue = ["api/queue.ts", "api/reports.ts"];
    let server = ["api/server.ts", "admin/server.ts"];
    let web = ["web/orders-button.tsx", "web/users-button.tsx"];
    let usages = json!({"target": "web/orders-button.tsx"});
    let calls: [(&str, Api, &str, [&str; 2], Value); 9] = [
        (
            "queueEdges",
            crate::queue_edges_json_impl,
            "roots",
            queue,
            json!({}),
        ),
        (
            "queueRelated",
            crate::queue_related_json_impl,
            "roots",
            queue,
            json!({}),
        ),
        (
            "serverRouteList",
            crate::server_route_list_json_impl,
            "roots",
            server,
            json!({}),
        ),
        (
            "serverRouteEdges",
            crate::server_route_edges_json_impl,
            "roots",
            server,
            json!({}),
        ),
        (
            "serverRouteRelated",
            crate::server_route_related_json_impl,
            "roots",
            server,
            json!({}),
        ),
        (
            "serverContracts",
            crate::server_contracts_json_impl,
            "roots",
            server,
            json!({}),
        ),
        (
            "reactAnalyze",
            crate::react_analyze_json_impl,
            "targets",
            web,
            json!({}),
        ),
        (
            "reactCheck",
            crate::react_check_json_impl,
            "targets",
            web,
            json!({"assertNoFetch": true}),
        ),
        (
            "reactUsages",
            crate::react_usages_json_impl,
            "targets",
            web,
            usages,
        ),
    ];
    for (name, function, other, [first, second], options) in calls {
        let input = |files: Value| with(options.clone(), &files);
        let one = alone(function, &input(json!({"files": [first]}))).unwrap();
        let both = alone(function, &input(json!({"files": [first, second]}))).unwrap();
        assert_ne!(one, both, "{name} must read files");
        for (names, expected) in [
            (json!({other: [first]}), &one),
            (json!({other: [first, second]}), &both),
            (json!({other: [first], "files": [second]}), &both),
        ] {
            assert_eq!(
                &alone(function, &input(names.clone())).unwrap(),
                expected,
                "{name} {names}"
            );
            let batch = batched(name, &input(names.clone()), &json!({})).unwrap();
            assert_eq!(&batch, expected, "{name} {names} in a batch");
        }
    }
}

#[test]
fn an_option_that_has_no_effect_is_rejected_by_name() {
    let calls: [(&str, Api, Value, &str); 21] = [
        (
            "queues",
            crate::queues_json_impl,
            json!({"files": []}),
            "files",
        ),
        (
            "queueEdges",
            crate::queue_edges_json_impl,
            json!({"direction": "deps"}),
            "direction",
        ),
        (
            "queueRelated",
            crate::queue_related_json_impl,
            json!({"files": ["a.ts"], "depth": 1}),
            "depth",
        ),
        (
            "queueCheck",
            crate::queue_check_json_impl,
            json!({"files": ["a.ts"]}),
            "files",
        ),
        (
            "serverRoutes",
            crate::server_routes_json_impl,
            json!({"roots": ["a.ts"]}),
            "roots",
        ),
        (
            "serverRouteList",
            crate::server_route_list_json_impl,
            json!({"depth": 1}),
            "depth",
        ),
        (
            "serverRouteEdges",
            crate::server_route_edges_json_impl,
            json!({"direction": "deps"}),
            "direction",
        ),
        (
            "serverRouteRelated",
            crate::server_route_related_json_impl,
            json!({"files": ["a.ts"], "depth": 1}),
            "depth",
        ),
        (
            "serverContracts",
            crate::server_contracts_json_impl,
            json!({"depth": 1}),
            "depth",
        ),
        (
            "reactAnalyze",
            crate::react_analyze_json_impl,
            json!({"depth": 1}),
            "depth",
        ),
        (
            "reactCheck",
            crate::react_check_json_impl,
            json!({"filters": ["a.ts"]}),
            "filters",
        ),
        (
            "reactUsages",
            crate::react_usages_json_impl,
            json!({"target": "a.tsx", "effort": "low"}),
            "effort",
        ),
        (
            "check",
            crate::check_json_impl,
            json!({"targets": ["a.ts"]}),
            "targets",
        ),
        (
            "playwrightCheck",
            crate::playwright_check_json_impl,
            json!({"files": ["a.ts"]}),
            "files",
        ),
        (
            "playwrightEdges",
            crate::playwright_edges_json_impl,
            json!({"assertUniqueTestIds": true}),
            "assertUniqueTestIds",
        ),
        (
            "playwrightRelated",
            crate::playwright_related_json_impl,
            json!({"files": ["a.ts"], "assertUniqueHtmlIds": true}),
            "assertUniqueHtmlIds",
        ),
        (
            "infraOutputs",
            crate::infra_swift::infra_outputs_json_impl,
            json!({"moduleDir": "infra", "address": "a.b"}),
            "address",
        ),
        (
            "infraTestFor",
            crate::infra_swift::infra_test_for_json_impl,
            json!({"tfFile": "a.tf", "moduleDir": "infra"}),
            "moduleDir",
        ),
        (
            "infraResourceRefs",
            crate::infra_swift::infra_resource_refs_json_impl,
            json!({"address": "a.b", "tfFile": "a.tf"}),
            "tfFile",
        ),
        (
            "symbols",
            crate::symbols_json_impl,
            json!({"files": ["a.ts"], "symbol": "a"}),
            "symbol",
        ),
        (
            "symbols",
            crate::symbols_json_impl,
            json!({"files": ["a.ts"], "mode": "signature-impact", "symbol": "a", "kinds": ["const"]}),
            "kinds",
        ),
    ];
    for (name, function, options, field) in calls {
        let expected = format!("unknown field `{field}` for `{name}`");
        let error = alone(function, &options).unwrap_err();
        assert!(
            error.starts_with(&format!("invalid options JSON: {expected}")),
            "{error}"
        );
        assert!(!error
            .split_once("expected one of")
            .unwrap()
            .1
            .contains(&format!("`{field}`")));
        let error = batched(name, &options, &json!({})).unwrap_err();
        assert!(error.starts_with(&expected), "{error}");
    }
}

#[test]
fn options_of_a_whole_run_are_rejected_in_a_report() {
    let error = alone(crate::resolve_config_json_impl, &json!({"effort": "low"})).unwrap_err();
    assert!(
        error.contains("unknown field `effort` for `resolveConfig`"),
        "{error}"
    );
    assert!(alone(crate::check_json_impl, &json!({"timings": true})).is_ok());
    for field in ["timings", "allowGrowth", "files"] {
        let error = batched("check", &json!({field: true}), &json!({})).unwrap_err();
        assert!(
            error.contains(&format!("unknown field `{field}` for `check`")),
            "{error}"
        );
    }
}

/// Callers keep one object for the project and pass it to every function.
#[test]
fn one_project_object_fits_functions_that_read_only_a_part_of_it() {
    let project = json!({"tsconfig": "tsconfig.json", "config": "explicit.yml"});
    let calls: [(&str, Api, Value); 6] = [
        ("check", crate::check_json_impl, json!({})),
        ("queues", crate::queues_json_impl, json!({})),
        ("reactAnalyze", crate::react_analyze_json_impl, json!({})),
        ("reactCheck", crate::react_check_json_impl, json!({})),
        (
            "reactUsages",
            crate::react_usages_json_impl,
            json!({"target": "web/orders-button.tsx"}),
        ),
        (
            "symbols",
            crate::symbols_json_impl,
            json!({"files": ["api/queue.ts"]}),
        ),
    ];
    for (name, function, options) in calls {
        let options = with(options, &project);
        alone(function, &options).unwrap_or_else(|error| panic!("{name}: {error}"));
        batched(name, &options, &json!({})).unwrap_or_else(|error| panic!("{name}: {error}"));
    }

    // A configuration does not depend on a tsconfig, and is no report of a batch.
    let config = json!({"config": "explicit.yml"});
    assert_eq!(
        alone(crate::resolve_config_json_impl, &project).unwrap(),
        alone(crate::resolve_config_json_impl, &config).unwrap()
    );
}

#[test]
fn shared_options_stay_accepted_beside_a_report_that_does_not_read_them() {
    let shared = json!({"config": "explicit.yml", "filters": ["api/**"]});
    for (name, options) in [
        ("check", json!({"effort": "low"})),
        ("reactAnalyze", json!({"files": ["web/orders-button.tsx"]})),
        ("symbols", json!({"files": ["api/queue.ts"]})),
    ] {
        batched(name, &options, &shared).unwrap_or_else(|error| panic!("{name}: {error}"));
    }
}

#[test]
fn nested_and_postgres_options_name_an_unknown_field() {
    let sql = crate::postgres_source::parse_postgres_sql_json_impl;
    let executed = crate::postgres_source::extract_executed_postgres_sql_json_impl;
    let source = json!({"fileName": "a.ts", "source": "", "path": "a.ts"});
    let import =
        json!({"fromFileName": "a.ts", "specifier": "b", "toFileName": "b.ts", "kind": "x"});
    for (function, options, field) in [
        (
            crate::postgres_lock_inventory_json_impl as Api,
            json!({"root": root(), "confg": "other.yml"}),
            "confg",
        ),
        (
            sql,
            json!({"sql": "SELECT 1", "filename": "a.sql"}),
            "filename",
        ),
        (
            sql,
            json!([{"sql": "SELECT 1", "filename": "a.sql"}]),
            "filename",
        ),
        (
            executed,
            json!({"importSpecifier": "@example/db", "sources": [source]}),
            "path",
        ),
        (
            executed,
            json!({"importSpecifier": "@example/db", "sources": [], "resolveImports": true, "resolvedImports": [import]}),
            "kind",
        ),
    ] {
        let error = function(options).unwrap_err().reason.to_string();
        assert!(
            error.contains(&format!("unknown field `{field}`, expected")),
            "{error}"
        );
    }
}

#[test]
fn a_saved_plan_is_a_path_or_a_document() {
    let both = json!({"plan": "plan.json", "planJson": {"selected_tests": []}});
    let error = crate::cli_parity::tests_comment_markdown_impl(both).unwrap_err();
    assert!(
        error
            .reason
            .contains("pass only one of `plan` and `planJson`"),
        "{error}"
    );
}

#[test]
fn include_diagnostics_is_accepted_on_react_analyze_and_check_only() {
    let options = json!({"includeDiagnostics": true});
    for (name, function, key) in [
        (
            "reactAnalyze",
            crate::react_analyze_json_impl as Api,
            "components",
        ),
        ("reactCheck", crate::react_check_json_impl, "findings"),
    ] {
        let single = alone(function, &options).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(single[key].is_array(), "{name}: {single}");
        assert!(single["incompleteFiles"].is_array(), "{name}: {single}");
        let batch = batched(name, &options, &json!({})).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(batch, single, "{name}");
    }
    for (name, function, rejected) in [
        (
            "reactUsages",
            crate::react_usages_json_impl as Api,
            json!({"target": "web/orders-button.tsx", "includeDiagnostics": true}),
        ),
        (
            "queueEdges",
            crate::queue_edges_json_impl,
            json!({"includeDiagnostics": true}),
        ),
    ] {
        let error = alone(function, &rejected).unwrap_err();
        assert!(
            error.contains(&format!("unknown field `includeDiagnostics` for `{name}`")),
            "{name}: {error}"
        );
    }
}

#[test]
fn a_function_without_a_list_leaves_the_check_to_its_own_options() {
    let options = json!({"depth": 1});
    assert!(reject_unread_in_report("flow", options.as_object().unwrap()).is_ok());
    assert!(reject_unread(SharedOptionsFunction::Queues, &options).is_err());
    // A value that is not an object gets its error from the parser.
    assert!(reject_unread(SharedOptionsFunction::Queues, &json!([])).is_ok());
}
