use super::{run, server_fixture, stdout};

#[test]
fn fastify_runtime_metadata_and_opaque_registrations() {
    let root = server_fixture("fastify-runtime");
    let root = root.to_str().unwrap();
    for view in ["routes", "edges", "contracts"] {
        let result = run(&["server", "--root", root, "--json", view]);
        let warnings = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "{warnings}");
        let json = stdout(&result);
        for path in ["/via/list", "/made/list", "/plain/hello", "/unused/live"] {
            assert!(json.contains(path), "{view}: {json}");
        }
        for file in ["computed", "compound", "replaced"] {
            let file = format!("routes/{file}/index.js");
            assert!(warnings.contains(&file), "{view}: {warnings}");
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
