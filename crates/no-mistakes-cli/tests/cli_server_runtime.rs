use super::{run, server_fixture, stdout};

#[test]
fn fastify_runtime_metadata_and_opaque_registrations() {
    let root = server_fixture("fastify-runtime");
    let root = root.to_str().unwrap();
    for view in ["routes", "edges", "contracts"] {
        let result = run(&["server", "--root", root, "--json", view]);
        let warnings = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "{warnings}");
        let report: serde_json::Value = serde_json::from_str(&stdout(&result)).unwrap();
        let data = if view == "contracts" {
            &report["routes"]
        } else {
            &report
        };
        let json = data.to_string();
        for path in ["/via/list", "/made/list", "/plain/hello", "/unused/live"] {
            assert!(json.contains(path), "{view}: {json}");
        }
        for file in ["computed", "compound", "replaced"] {
            let file = format!("routes/{file}/index.js");
            assert!(warnings.contains(&file), "{view}: {warnings}");
            if view == "contracts" {
                let diagnostics = report["diagnostics"].as_array().unwrap();
                assert!(
                    diagnostics.iter().any(|d| {
                        d["severity"] == "warning" && d["message"].as_str().unwrap().contains(&file)
                    }),
                    "{report}"
                );
            }
            assert!(!json.contains(&file), "{view}: {json}");
        }
        for path in ["/dead", "/alias/list", "/custom/", "/extra", "/old/list"] {
            assert!(!json.contains(path), "{view}: {json}");
        }
        assert!(warnings.contains("routes-extra/index.tsx"), "{warnings}");
    }
    let url = run(&["server", "--root", root, "--json", "routes", "/list"]);
    let warnings = String::from_utf8_lossy(&url.stderr);
    for line in 2..=4 {
        assert!(
            warnings.contains(&format!(
                "routes/opaque/index.js:{line}: Cannot resolve Fastify"
            )),
            "{warnings}"
        );
    }
}

#[test]
fn fastify_runtime_write_order_keeps_only_current_plugin_metadata() {
    let root = server_fixture("fastify-runtime");
    let result = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "routes",
    ]);
    let warnings = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{warnings}");
    let json = stdout(&result);
    for file in [
        "routes/guarded-binding/index.js",
        "routes/maybe-bound/index.js",
        "routes/maybe-detached/index.js",
        "routes/branch-key/index.js",
        "routes/branch-prefix/index.js",
        "routes/compound-enabled/index.js",
        "routes/opaque-key/index.js",
        "routes/second-export/index.js",
        "routes/chain/index.js",
        "conditional/item.js",
        "bare/item.js",
    ] {
        assert!(warnings.contains(file), "{file}: {warnings}");
        assert!(!json.contains(file), "{file}: {json}");
    }
    for route in [
        "/plain/hello",
        "/made/list",
        "/known/stable",
        "/attached-prefix/item",
        "/public/item",
        "/chained/item",
        "/reverse/item",
        "/direct-plugin/item",
        "/declared/item",
        "/certain/item",
        "/again/item",
        "/later/item",
        "/detached/current",
        "/detached-after/item",
    ] {
        assert!(json.contains(route), "{route}: {json}");
    }
    assert!(!json.contains("routes/rebound-disabled/"), "{json}");
    assert!(!json.contains("/old/current"), "{json}");
}

#[test]
fn express_chains_keep_routes_only_on_known_receivers() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/fixture/express-chain");
    let output = run(&["server", "routes", "--root", root.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        stdout(&output).lines().collect::<Vec<_>>(),
        [
            "get api/users/chains.ts -> /users",
            "get api/users/chains.ts -> /users",
            "get api/users/chains.ts -> /enabled",
            "get api/users/chains.ts -> /disabled",
            "get api/users/chains.ts -> /engine",
            "get api/users/chains.ts -> /param",
            "all api/users/chains.ts -> /all",
            "get api/users/chains.ts -> /after-all",
            "post api/users/chains.ts -> /router",
            "get api/users/prefix.ts -> /",
            "get api/users/routes.ts -> /users",
            "get api/users/routes.ts -> /count",
            "post api/users/routes.ts -> /users",
        ]
    );
}

#[test]
fn configured_http_helper_warnings_stay_out_of_server_contracts() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/configured-clients");
    let root = root.to_str().unwrap();
    for args in [
        vec!["server", "--root", root, "--json", "edges"],
        vec![
            "server",
            "--root",
            root,
            "--json",
            "related",
            "api/items.ts",
        ],
    ] {
        let output = run(&args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{stderr}");
        assert!(stderr.contains("src/unknown.ts:2"), "{stderr}");
        assert!(
            stderr.contains("Configured HTTP helper URL could not be resolved"),
            "{stderr}"
        );
    }
    let output = run(&["server", "--root", root, "--json", "contracts"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(stderr.trim().is_empty(), "unexpected stderr: {stderr}");
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(json["diagnostics"], serde_json::json!([]));
    assert_eq!(json["clientRefs"], serde_json::json!([]));
    assert_eq!(json["mismatches"], serde_json::json!([]));
    assert!(json.get("unjudged").is_none(), "{json}");
}
