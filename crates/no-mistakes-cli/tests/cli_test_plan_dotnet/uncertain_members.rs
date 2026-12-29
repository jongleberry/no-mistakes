use super::*;
use std::path::PathBuf;

// The fixture's `dotnet` stands in for the SDK and prints saved evaluations.
// Windows does not run the script, so these cases are not for it: it reads the
// project files, where a conditional link also cuts the project's own link.
fn report(case: &str, args: &[&str]) -> Option<serde_json::Value> {
    if no_mistakes_invocation::platform::path::is_windows_host() {
        return None;
    }
    let base: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/dotnet-uncertain-members");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", &base)
        .args(args)
        .arg("--root")
        .arg(base.join(case))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(
        output.status.code().is_some_and(|code| code < 2),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Some(serde_json::from_str(&stdout(&output)).unwrap())
}

fn changed(case: &str, file: &str) -> Option<serde_json::Value> {
    report(case, &["tests", "plan", "dotnet", "--full-suite-threshold=off", "--changed-file", file])
}

fn entries<'a>(report: &'a serde_json::Value, list: &str) -> &'a [serde_json::Value] {
    report[list].as_array().unwrap()
}

#[test]
fn a_conditional_alias_does_not_hide_a_fact() {
    for (case, kind) in [
        ("alias", serde_json::Value::Null),
        ("alias-plain", "support".into()),
        // MSBuild listed the file, so its condition leaves no doubt.
        ("alias-listed", "support".into()),
    ] {
        let Some(plan) = changed(case, "Unit/Subject.cs") else {
            return;
        };
        let test = entries(&plan, "selected_tests")
            .iter()
            .find(|test| test["test_file"] == "Unit/OrderTests.cs")
            .unwrap();

        assert_eq!(test["kind"], kind, "{case} {plan}");
    }
}

#[test]
fn a_conditionally_removed_file_is_unanalyzable() {
    for (case, expected) in [
        ("removed", &["Lib/Legacy.cs"][..]),
        ("removed-plain", &[][..]),
    ] {
        let Some(report) = report(case, &["check"]) else {
            return;
        };
        let files: Vec<_> = entries(&report, "rules")
            .iter()
            .map(|finding| finding["file"].as_str().unwrap())
            .collect();

        assert_eq!(files, expected, "{case} {report}");
    }
}

#[test]
fn a_conditional_link_takes_no_ownership() {
    // `Tools` links `Price.cs` under a condition and links nothing of `Fee.cs`.
    for (used, user) in [
        ("Lib/Rate.cs", "Lib/Price.cs"),
        ("Lib/Tax.cs", "Lib/Fee.cs"),
    ] {
        let Some(report) = report("owner", &["dependents", used]) else {
            return;
        };

        assert!(
            entries(&report, "files")
                .iter()
                .any(|file| file["path"] == user),
            "{report}"
        );
    }
}

#[test]
fn a_conditional_link_keeps_the_test_of_its_project() {
    let Some(plan) = changed("owner", "Lib/Rate.cs") else {
        return;
    };

    assert!(
        entries(&plan, "selected_tests")
            .iter()
            .any(|test| test["test_file"] == "Linked/RateTests.cs"),
        "{plan}"
    );
}

#[test]
fn a_conditional_link_binds_names_in_both_projects() {
    // `Lib` owns `Report.cs`. `Tests` links it under a condition, and each
    // project has its own `Clock`.
    for clock in ["Lib/Clock.cs", "Tests/Clock.cs"] {
        let Some(report) = report("shared", &["dependents", clock]) else {
            return;
        };

        assert!(
            entries(&report, "files")
                .iter()
                .any(|file| file["path"] == "Lib/Report.cs"),
            "{clock} {report}"
        );
    }
}
