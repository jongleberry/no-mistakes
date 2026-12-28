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
    assert_go_caller("service/send.go", "Send", "service/use.go");
}

#[test]
fn go_method_and_package_function_sharing_a_name_keep_receiver_calls() {
    assert_go_caller("shared/send.go", "Send", "shared/use.go");
}

#[test]
fn go_named_map_keys_retain_local_and_qualified_references() {
    assert_go_caller("keys/key.go", "Key", "keys/use.go");
    assert_go_caller("keys/key.go", "HeaderKey", "keys/header.go");
    assert_go_caller("keys/key.go", "PublicKey", "consumer/use.go");
}

fn assert_go_caller(file: &str, name: &str, caller: &str) {
    let fixture = "native-dependents";
    let sites = query_in(fixture, &["call-sites", file, name]);
    assert_eq!(
        super::files(&sites["callSites"], "file"),
        super::set(&[caller])
    );
    let users = query_in(
        fixture,
        &["dependents", &format!("{file}#{name}"), "--depth", "1"],
    );
    assert_eq!(super::files(&users["files"], "path"), super::set(&[caller]));
    let report = query_in(fixture, &["dead-exports", file]);
    let rows = report["results"].as_array().unwrap();
    let declaration = rows.iter().find(|row| row["name"] == name).unwrap();
    assert_eq!(declaration["referenced"], true);
}

#[test]
fn go_private_map_key_is_a_symbol_candidate_only() {
    let users = |root: &str| {
        let report = query_in("native-dependents", &["dependents", root]);
        super::files(&report["files"], "path")
    };
    assert!(users("private/a.go").is_empty());
    assert_eq!(users("private/a.go#key"), super::set(&["private/b.go"]));
}

#[test]
fn go_keeps_both_explicit_import_aliases() {
    for name in ["Send", "Other"] {
        assert_go_caller("duplicates/send.go", name, "bindings/explicit.go");
    }
}

#[test]
fn go_keeps_default_package_name_alongside_an_alias() {
    for name in ["Send", "Other"] {
        assert_go_caller("paired/send.go", name, "bindings/default.go");
    }
}

#[test]
fn go_test_only_key_is_visible_only_to_package_tests() {
    let report = query_in(
        "native-dependents",
        &["dependents", "visibility/x_test.go#key", "--depth", "1"],
    );
    assert_eq!(
        super::files(&report["files"], "path"),
        super::set(&["visibility/use_test.go"])
    );
}

#[test]
fn python_attribute_writes_only_count_values_read() {
    let fixture = "native-dependents";
    let report = query_in(fixture, &["dead-exports", "py/picking.py"]);
    let rows = report["results"].as_array().unwrap();
    let pack = rows.iter().find(|row| row["name"] == "pack").unwrap();
    assert_eq!(pack["referenced"], false);
    for (name, expected) in [
        ("pack", None),
        ("Options", Some("py/augment.py")),
        ("nested", Some("py/nested_store.py")),
    ] {
        let sites = query_in(fixture, &["call-sites", "py/picking.py", name]);
        assert_eq!(
            super::files(&sites["callSites"], "file"),
            expected.into_iter().map(String::from).collect()
        );
    }
}
