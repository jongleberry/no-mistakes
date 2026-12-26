use super::{Command, rules_path};

fn python_report(suite: &str, args: &[&str]) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .args(["--format", "json", "--root"])
        .arg(rules_path("forbidden-dependencies", suite, ""))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn python_visibility_keeps_resolvable_providers() {
    let report = python_report(
        "python-providers",
        &["call-sites", "shop/orders.py", "Status"],
    );
    let sites = report["callSites"].as_array().unwrap();
    for file in [
        "stars.py",
        "via_star.py",
        "use_alias.py",
        "use_child.py",
        "use_cleanup.py",
    ] {
        assert!(
            sites.iter().any(|site| site["file"] == file),
            "{file}: {report}"
        );
    }
    for file in ["use_optional.py", "use_breaks.py"] {
        let result = python_report("python-providers", &["dependencies", file, "--depth", "1"]);
        assert_eq!(result["files"].as_array().unwrap().len(), 1, "{result}");
        assert_eq!(
            result["files"][0]["via"],
            serde_json::json!(["python-import"])
        );
    }
}

#[test]
fn python_visibility_warns_only_for_unproven_providers() {
    let plan = python_report(
        "python-providers",
        &[
            "tests",
            "plan",
            "python",
            "--changed-file",
            "shop/orders.py",
        ],
    );
    let warnings = plan["warnings"].as_array().unwrap();
    let mut files: Vec<_> = warnings
        .iter()
        .filter(|w| w["type"] == "python-import-unresolved")
        .map(|w| w["file"].as_str().unwrap())
        .collect();
    files.sort_unstable();
    assert_eq!(
        files,
        [
            "breaks.py",
            "fallback.py",
            "maybe.py",
            "optional.py",
            "reverse.py",
            "stars.py"
        ],
        "{plan}"
    );
}

#[test]
fn python_visibility_skips_unreachable_imports() {
    let report = python_report(
        "python-unreachable",
        &["dependencies", "dead.py", "--depth", "1"],
    );
    assert_eq!(report["files"], serde_json::json!([]));
}
