use super::{TestFramework, SERVICE};
use crate::tests::plan::{generate_plan, resource_plan_args};
use crate::tests::TestPlan;
use std::path::Path;

fn plan(changed: &str) -> TestPlan {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jupiter-services")
        .canonicalize()
        .unwrap();
    let mut args = resource_plan_args(&root, root.join(changed));
    args.config = Some(root.join(".no-mistakes.json"));
    args.framework = Some(TestFramework::Java);
    generate_plan(&args).unwrap()
}

#[test]
fn junit_extension_warns_for_provider_and_import_without_adding_tests() {
    for changed in [
        "active/src/main/java/active/Hook.java",
        "active/src/main/java/support/Clock.java",
    ] {
        let result = plan(changed);
        assert_eq!(result.selected_tests.len(), 1);
        assert_eq!(
            result.selected_tests[0].test_file,
            "active/src/test/java/checks/DirectTest.java"
        );
        assert!(!result.fallback_triggered);
        assert_eq!(result.warnings.len(), 1, "{changed}: {:?}", result.warnings);
        let warning = &result.warnings[0];
        assert_eq!(warning.r#type, "junit-extension-autodetection");
        assert_eq!(warning.file, changed);
        assert!(warning
            .message
            .contains(&format!("active/src/test/resources/{SERVICE}")));
    }
}

#[test]
fn junit_extension_requires_registration_and_enabled_detection() {
    for package in ["disabled", "unregistered", "maven", "groovy", "kotlin"] {
        let result = plan(&format!("{package}/src/main/java/{package}/Hook.java"));
        assert_eq!(
            result
                .warnings
                .iter()
                .any(|w| w.r#type == "junit-extension-autodetection"),
            matches!(package, "maven" | "groovy" | "kotlin"),
            "{package}: {:?}",
            result.warnings
        );
    }
}
