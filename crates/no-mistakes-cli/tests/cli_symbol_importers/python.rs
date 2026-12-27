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

#[test]
fn rails_job_root_reaches_the_producer() {
    let producer = "app/controllers/users_controller.rb";
    let report = query_in(
        "rails-job-root",
        &["dependents", &format!("{producer}#orders:WelcomeJob")],
    );
    assert_eq!(report["files"][0]["job"], "orders:WelcomeJob");
    assert_eq!(report["files"][1]["path"], producer);
    assert_eq!(report["files"][1]["via"][0], "queue-enqueue");
}

#[test]
fn go_package_references_include_private_functions() {
    let users = query_in(
        "native-dependents",
        &["dependents", "a/file.go#pack", "--depth", "1"],
    );
    assert_eq!(
        super::files(&users["files"], "path"),
        super::set(&["a/local.go"])
    );
}

#[test]
fn go_references_follow_the_import_qualifier() {
    for (package, caller) in [("a", "client/uses.go"), ("b", "client/mixed.go")] {
        let file = format!("{package}/file.go");
        let users = query_in("native-dependents", &["dependents", &format!("{file}#New")]);
        assert_eq!(super::files(&users["files"], "path"), super::set(&[caller]));
        let sites = query_in("native-dependents", &["call-sites", &file, "New"]);
        assert_eq!(
            super::files(&sites["callSites"], "file"),
            super::set(&[caller])
        );
    }
}

#[test]
fn native_queries_explain_unsupported_modes() {
    let root = crate::common::fixture("native-dependents");
    for (command, file, option, message) in [
        ("dependents", "a/file.go#New", "--symbols", "omit --symbols"),
        (
            "dependents",
            "py/helpers.py#pack",
            "--symbols",
            "omit --symbols",
        ),
        (
            "exports-of",
            "file.c",
            "--no-importers",
            "JavaScript and TypeScript only",
        ),
    ] {
        let output = crate::common::run(&[
            "--lock-timeout",
            "0",
            command,
            file,
            option,
            "--root",
            root.to_str().unwrap(),
        ]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(message));
    }
}

#[test]
fn go_method_calls_keep_exported_methods_live() {
    let fixture = "native-dependents";
    let sites = query_in(fixture, &["call-sites", "service/send.go", "Send"]);
    assert_eq!(sites["callSites"][0]["file"], "service/use.go");
    let users = query_in(fixture, &["dependents", "service/send.go#Send"]);
    assert_eq!(users["files"][0]["path"], "service/use.go");
    let report = query_in(fixture, &["dead-exports", "service/send.go"]);
    let method = report["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "Send")
        .unwrap();
    assert_eq!(method["referenced"], true);
}
