use super::{run, server_fixture, stdout};

#[test]
fn server_routes_scopes_autoload_warnings_to_affected_files() {
    let root = server_fixture("fastify-options");
    let root = root.to_str().unwrap();
    let query = |file| run(&["server", "--root", root, "--json", "routes", file]);
    let hidden = query("custom/private/index.ts");
    assert!(hidden.status.success());
    assert_eq!(stdout(&hidden).trim(), "[]");
    assert!(String::from_utf8_lossy(&hidden.stderr).contains("app.ts:7: Cannot resolve Fastify"));
    let visible = query("flat/harbor/index.ts");
    assert!(!String::from_utf8_lossy(&visible.stderr).contains("Fastify"));
}

#[test]
fn server_projections_warn_when_autoload_paths_are_unknown() {
    let root = server_fixture("fastify-review");
    for command in ["edges", "related", "contracts"] {
        let mut args = vec![
            "server",
            "--root",
            root.to_str().unwrap(),
            "--json",
            command,
        ];
        if command == "related" {
            args.push("/hours");
        }
        let output = run(&args);
        let warnings = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{command}: {warnings}");
        assert_eq!(
            warnings.matches("app.ts:5: Cannot resolve Fastify").count(),
            1,
            "{command}: {warnings}"
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap();
    }
}
