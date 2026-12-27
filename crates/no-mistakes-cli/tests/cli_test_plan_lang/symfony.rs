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
    let copy =
        crate::saved_fixture::materialize_path(&fixture("issue-9929-review").join("registrations"));
    let denied = copy.path().join("src/Mailer.php");
    std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(denied).is_ok() {
        return;
    }
    for stem in ["explicit", "resource", "excluded", "local", "id"] {
        let file = format!("config/{stem}.yml");
        let output = run(&[
            "tests",
            "plan",
            "php",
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
            plan["groups"][0]["selected"],
            serde_json::json!(["tests/OrderTest.php"]),
            "{file}"
        );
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
