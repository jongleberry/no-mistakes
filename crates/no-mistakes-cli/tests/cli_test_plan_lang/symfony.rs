use super::super::selected;
use super::{ci_service_plan, fixture, DEFAULT};

#[test]
fn symfony_parents_resolve_without_fallback() {
    let root = fixture("issue-9929-review").join("registrations");
    for file in ["config/local.yml", "config/imported.yml"] {
        let plan = ci_service_plan(&root, DEFAULT, file);
        assert_eq!(plan["fallback_triggered"], false, "{file}: {plan}");
        assert_eq!(
            selected(&plan),
            ["tests/MailerTest.php", "tests/OrderTest.php"],
            "{file}"
        );
        assert!(!plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["file"] == file));
    }
}

#[test]
fn symfony_unresolved_registrations_preserve_sibling_and_widen() {
    let root = fixture("issue-9929-review").join("registrations");
    for stem in [
        "ambiguous",
        "invalid-child",
        "invalid-template",
        "cycle",
        "missing",
        "unknown",
        "parameter",
        "factory",
        "stack",
        "arguments",
        "properties",
        "calls",
        "inline-factory",
        "configurator",
    ] {
        let file = format!("config/{stem}.yml");
        let plan = ci_service_plan(&root, DEFAULT, &file);
        assert_eq!(plan["fallback_triggered"], true, "{file}: {plan}");
        assert_eq!(
            plan["groups"][0]["selected"],
            serde_json::json!(["tests/OrderTest.php"]),
            "{file}"
        );
        assert_eq!(
            plan["groups"][1]["selected"],
            serde_json::json!(["tests/MailerTest.php"]),
            "{file}"
        );
        assert!(plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["file"] == file));
    }
}

#[cfg(unix)]
#[test]
fn symfony_unreadable_registration_respects_resource_exclusions() {
    use crate::common::{run, stdout};
    use std::os::unix::fs::PermissionsExt;
    let fixture_root = fixture("issue-9929-review");
    for siblings in [false, true] {
        let copy = crate::saved_fixture::materialize_path(&fixture_root);
        let root = copy.path();
        let config = if siblings {
            "siblings.yml"
        } else {
            "scoped.yml"
        };
        std::fs::copy(root.join(config), root.join(DEFAULT)).unwrap();
        let denied = root.join("registrations/src/Mailer.php");
        std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(denied).is_ok() {
            return;
        }
        for stem in [
            "explicit", "resource", "excluded", "local", "id", "template",
        ] {
            let file = format!("registrations/config/{stem}.yml");
            let output = run(&[
                "tests",
                "plan", "php",
                "--full-suite-threshold=off",
                "--root",
                copy.path().to_str().unwrap(),
                "--environment",
                "ci",
                "--changed-file",
                &file,
                "--format",
                "json",
            ]);
            assert!(output.status.success(), "{output:?}");
            let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
            assert_eq!(
                plan["fallback_triggered"],
                stem != "excluded",
                "{file}: {plan}"
            );
            assert_eq!(
                plan["warnings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|w| w["file"] == file),
                stem != "excluded",
                "{file}"
            );
            let traced = plan["groups"][0]["selected"].as_array().unwrap();
            assert!(
                traced
                    .iter()
                    .any(|t| t == "registrations/tests/OrderTest.php"),
                "{file}"
            );
            if siblings && stem == "explicit" {
                assert!(traced.iter().any(|t| t == "matrix/tests/MailerTest.php"));
            }
        }
    }
}

#[test]
fn symfony_class_in_an_unconfigured_app_is_unresolved() {
    let root = fixture("issue-9929-review");
    let plan = ci_service_plan(&root, "scoped.yml", "registrations/config/outside.yml");
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert_eq!(
        plan["groups"][0]["selected"],
        serde_json::json!(["registrations/tests/OrderTest.php"])
    );
}

#[test]
fn symfony_template_file_changes_follow_the_effective_child_class() {
    let root = fixture("issue-9929-review").join("registrations");
    for file in [
        "config/template.yml",
        "config/middle.yml",
        "config/chain.yml",
    ] {
        let plan = ci_service_plan(&root, DEFAULT, file);
        assert_eq!(plan["fallback_triggered"], false, "{file}: {plan}");
        assert_eq!(
            selected(&plan),
            ["tests/MailerTest.php", "tests/OrderTest.php"],
            "{file}"
        );
        let deps = super::paths(&root, DEFAULT, "dependencies", file);
        assert_eq!(deps, ["src/Mailer.php", "src/Order.php"]);
    }
    let class = ci_service_plan(&root, DEFAULT, "src/Mailer.php");
    assert_eq!(selected(&class), ["tests/MailerTest.php"]);
}

#[test]
fn symfony_parent_gaps_keep_known_tests_and_report_every_supplier() {
    let root = fixture("issue-10184");
    let order = "tests/OrderTest.php";
    let mailer = "tests/MailerTest.php";
    for (file, gap, traced) in [
        (
            "config/missing.yml",
            Some("missing parent vendor_base"),
            vec![order],
        ),
        (
            "config/ancestor.yml",
            Some("ambiguous parent duplicate"),
            vec![order],
        ),
        ("foreign/config/shared.yml", None, vec![mailer, order]),
        ("config/control.yml", None, vec![order]),
    ] {
        for ci in [false, true] {
            let plan = if ci {
                ci_service_plan(&root, DEFAULT, file)
            } else {
                let args = [
                    "tests",
                    "plan", "php",
                    "--full-suite-threshold=off",
                    "--changed-file",
                    file,
                    "--format",
                    "json",
                ];
                serde_json::from_str(&super::query(&root, DEFAULT, &args)).unwrap()
            };
            let fallback = ci && gap.is_some();
            assert_eq!(plan["fallback_triggered"], fallback, "{plan}");
            let warning = plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .find(|w| w["file"] == file);
            if let Some(detail) = gap {
                assert!(
                    warning.unwrap()["message"]
                        .as_str()
                        .unwrap()
                        .contains(detail),
                    "{plan}"
                );
            } else {
                assert!(warning.is_none(), "{plan}");
            }
            if fallback {
                assert_eq!(
                    plan["groups"][0]["selected"],
                    serde_json::json!(traced),
                    "{plan}"
                );
                assert_eq!(
                    plan["groups"][1]["selected"],
                    serde_json::json!([mailer]),
                    "{plan}"
                );
            } else {
                assert_eq!(selected(&plan), traced, "{plan}");
            }
        }
    }
}

#[test]
fn symfony_keeps_an_inherited_class_across_ancestor_gaps() {
    let root = fixture("symfony-parents");
    for stem in ["intermediate", "ambiguous", "control"] {
        let file = format!("config/{stem}.yml");
        let plan = ci_service_plan(&root, DEFAULT, &file);
        assert_eq!(
            plan["groups"][0]["selected"],
            serde_json::json!(["tests/OrderTest.php"]),
            "{plan}"
        );
        assert_eq!(
            plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|warning| warning["file"] == file),
            stem != "control"
        );
    }
}

#[test]
fn symfony_shared_template_uses_the_loading_apps_mailer() {
    let root = fixture("issue-10184");
    for (file, expected) in [("src/Mailer.php", true), ("foreign/src/Mailer.php", false)] {
        let output = super::query(
            &root,
            DEFAULT,
            &["call-sites", file, "Mailer", "--format", "paths"],
        );
        assert_eq!(
            output
                .lines()
                .any(|path| path == "foreign/config/shared.yml"),
            expected,
            "{file}: {output}"
        );
    }
}
