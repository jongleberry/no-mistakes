use super::query_in;

#[test]
fn python_pack_has_a_resolved_caller() {
    let report = query_in("python-pack", &["dead-exports", "helpers/picking.py"]);
    assert_eq!(report["partial"], false);
    assert_eq!(report["anyDead"], false);
    assert_eq!(report["results"][0]["importerCount"], 1);
    let users = query_in("python-pack", &["dependents", "helpers/picking.py#pack"]);
    assert_eq!(users["files"][0]["path"], "api/uses.py");
}

#[test]
fn python_pack_with_conditional_module_is_uncertain() {
    let report = query_in("python-uncertain", &["dead-exports", "helpers/picking.py"]);
    assert_eq!(report["partial"], true);
    assert_eq!(report["anyDead"], false);
    assert_eq!(report["results"][0]["uncertain"], true);
}

#[test]
fn native_symbol_queries_use_language_evidence_or_explain_the_limit() {
    use crate::common::{run, stdout};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/lang-frontends/language-symbols");
    let query = |command, file| {
        run(&[
            command,
            file,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ])
    };
    let go = query("dependents", "go/greet.go#Greet");
    let report: serde_json::Value = serde_json::from_str(&stdout(&go)).unwrap();
    assert_eq!(report["files"][0]["path"], "go/use.go");
    for (command, file, reason) in [
        ("dependents", "rails/greeter.rb#Greeter", "unsupported"),
        ("exports-of", "go/greet.go", "Use symbols"),
    ] {
        let output = query(command, file);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(reason));
    }
}
