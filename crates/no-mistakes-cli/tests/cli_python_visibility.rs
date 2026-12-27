use crate::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use std::process::Command;

#[test]
fn forbidden_dependencies_python_visibility() {
    let report = assert_saved_fixture_report(
        "forbidden_dependencies_python_visibility",
        &[crate::check_json_case::case(
            "shop",
            "test-cases/rules/forbidden-dependencies/python-visibility",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let findings = report["shop"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["file"], "shop/send.py");
    assert_eq!(findings[0]["target"], "shop/users.py");
}

#[test]
fn python_visibility_follows_only_the_imported_status() {
    let root = rules_path("forbidden-dependencies", "python-visibility", "");
    let paths = |direction: &str, file: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                direction, file, "--depth", "1", "--format", "paths", "--root",
            ])
            .arg(&root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap().replace('\r', "")
    };
    assert_eq!(
        paths("dependencies", "shadow.py"),
        "src/harbor/__init__.py\n"
    );
    assert_eq!(
        paths("dependencies", "expressions.py"),
        "src/harbor/__init__.py\n"
    );
    assert_eq!(
        paths("dependencies", "handler.py"),
        "src/harbor/__init__.py\n"
    );
    assert_eq!(
        paths("dependencies", "pattern.py"),
        "src/harbor/__init__.py\n"
    );
    assert_eq!(
        paths("dependencies", "chosen.py"),
        "reexports.py\nshop/orders.py\n"
    );
    assert_eq!(paths("dependencies", "consumer.py"), "rebound.py\n");
    assert_eq!(
        paths("dependencies", "winner.py"),
        "facade.py\nshop/users.py\n"
    );
    assert_eq!(
        paths("dependencies", "shop/views.py"),
        "shop/__init__.py\nshop/orders.py\n"
    );
    assert_eq!(
        paths("dependents", "shop/users.py"),
        "facade.py\nshop/send.py\nwinner.py\n"
    );
    assert_eq!(
        paths("dependents", "shop/orders.py"),
        "annotation.py\nchosen.py\nempty.py\nfacade.py\nfiltered.py\nglobals.py\nknown.py\nnested.py\nread.py\nreexports.py\nshop/__init__.py\nshop/inside.py\nshop/views.py\nstar.py\ntest_orders.py\nuse_empty.py\nuse_known.py\n"
    );
    assert_eq!(
        paths("dependents", "src/harbor/flags.py"),
        "annotated.py\nclass_body.py\nconditional.py\ndisplay.py\ndotted.py\nlater.py\nlocal.py\nouter.py\nrebound.py\nreport.py\nsrc/harbor/__init__.py\n"
    );
}

#[test]
fn python_visibility_warns_about_unparsed_production_bindings() {
    let root = rules_path("forbidden-dependencies", "python-unparsed", "");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "tests",
            "plan",
            "python",
            "--changed-file",
            "ledger.py",
            "--format",
            "json",
            "--root",
        ])
        .arg(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    for file in [
        "choice.py",
        "retry.py",
        "modes.py",
        "loop.py",
        "partial.py",
        "walrus.py",
    ] {
        assert!(
            plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["file"] == file && w["type"] == "python-import-unresolved"),
            "{file}: {plan}"
        );
    }
    assert!(
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning["file"] == "importer.py"
                && warning["type"] == "python-import-unresolved"),
        "{plan}"
    );
    assert!(
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning["file"] == "ledger.py"
                && warning["type"] == "python-import-unresolved"),
        "{plan}"
    );
}

#[test]
fn python_visibility_call_sites_follow_reexported_aliases() {
    let root = rules_path("forbidden-dependencies", "python-visibility", "");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "call-sites",
            "shop/orders.py",
            "Status",
            "--format",
            "json",
            "--root",
        ])
        .arg(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let sites = report["callSites"].as_array().unwrap();
    assert!(sites.iter().any(|site| site["file"] == "globals.py"));
    assert!(sites.iter().any(|site| site["file"] == "annotation.py"));
    assert!(
        sites
            .iter()
            .any(|site| site["file"] == "read.py" && site["line"] == 3),
        "{report}"
    );
    assert!(!sites.iter().any(|site| site["file"] == "shop/send.py"));
}

#[test]
fn python_visibility_conditional_writes_do_not_prove_a_provider() {
    let root = rules_path("forbidden-dependencies", "python-unparsed", "");
    for (file, expected) in [("partial_user.py", "partial.py"), ("walrus.py", "coins.py")] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "dependencies",
                file,
                "--depth",
                "1",
                "--format",
                "json",
                "--root",
            ])
            .arg(&root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            report["files"],
            serde_json::json!([{"path": expected, "depth": 1, "via": ["python-import"]}])
        );
    }
}

#[path = "cli_python_providers.rs"]
mod providers;
