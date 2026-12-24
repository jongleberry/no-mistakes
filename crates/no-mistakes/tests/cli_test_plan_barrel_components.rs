// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn plan(framework: &str, changed: &str, options: &[&str]) -> Value {
    plan_input(framework, &["--changed-file", changed], options)
}

fn plan_input(framework: &str, input: &[&str], options: &[&str]) -> Value {
    let root = fixture(&format!("{framework}-barrel-components"));
    let mut args = vec!["tests", "plan", framework, "--json", "--root"];
    args.push(root.to_str().unwrap());
    args.extend(input);
    args.extend(options);
    let output = run(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    plan
}

/// Each selected test by its short name, such as `modal` for `tests/modal.test.tsx`.
fn selected(plan: &Value) -> Vec<&str> {
    let tests = plan["selected_tests"].as_array().unwrap();
    tests
        .iter()
        .map(|test| {
            let file = test["test_file"].as_str().unwrap();
            let name = file.rsplit('/').next().unwrap();
            name.split('.').next().unwrap()
        })
        .collect()
}

/// A page that reads the barrel as a whole can render any of its components.
const WHOLE_BARREL: [&str; 2] = ["lazy", "namespace"];

#[test]
fn a_component_behind_a_barrel_selects_the_tests_of_the_pages_that_use_it() {
    let cases: &[(&str, &[&str])] = &[
        ("src/ui/button.tsx", &["button", "relative", "value"]),
        ("src/ui/modal.tsx", &["modal", "value"]),
        // `export { Toast as Notice }`
        ("src/ui/toast.tsx", &["notice"]),
        // `export { default as Avatar }`
        ("src/ui/avatar.tsx", &["avatar"]),
        // `export *`
        ("src/ui/card.tsx", &["card"]),
        // Two barrels in a row, by name and by star.
        ("src/ui/forms/field.tsx", &["field"]),
        ("src/ui/forms/picker.tsx", &["picker"]),
    ];
    for (changed, pages) in cases {
        let plan = plan("vitest", changed, &[]);
        let mut expected = [pages, &WHOLE_BARREL[..]].concat();
        expected.sort_unstable();
        assert_eq!(selected(&plan), expected, "{changed}: {plan:#}");
    }
}

#[test]
fn a_component_behind_a_workspace_package_selects_only_its_own_test() {
    let chip = plan("vitest", "packages/kit/src/chip.tsx", &[]);
    assert_eq!(selected(&chip), ["chip"]);
    let tag = plan("vitest", "packages/kit/src/tag.tsx", &[]);
    assert_eq!(selected(&tag), ["tag"]);
}

#[test]
fn a_barrel_that_cannot_be_read_by_name_keeps_every_test() {
    // The barrel has code of its own.
    let clock = plan("vitest", "src/live/clock.tsx", &[]);
    assert_eq!(selected(&clock), ["clock", "timer"]);
    // `Chart` can come from the `export *` of a package that is not installed.
    let axis = plan("vitest", "src/mixed/axis.tsx", &[]);
    assert_eq!(selected(&axis), ["axis", "chart"]);
}

#[test]
fn a_limit_is_not_spent_on_the_tests_of_sibling_components() {
    let plan = plan(
        "vitest",
        "packages/kit/src/tag.tsx",
        &["--limit-files", "1"],
    );
    assert_eq!(selected(&plan), ["tag"]);
    assert_eq!(plan["warnings"], json!([]));
}

#[test]
fn a_component_behind_a_barrel_selects_the_specs_of_its_pages() {
    let cases: &[(&str, &[&str])] = &[
        ("web/components/button.tsx", &["cards", "home"]),
        ("web/components/modal.tsx", &["cards", "settings"]),
        ("web/components/card.tsx", &["cards"]),
        // The barrel has an `export * as Layout`, which no plan narrows.
        ("web/panels/layout.tsx", &["columns", "legal"]),
        ("web/panels/footer.tsx", &["columns", "legal"]),
    ];
    for (changed, specs) in cases {
        let plan = plan("playwright", changed, &["--environment", "pullRequest"]);
        assert_eq!(selected(&plan), *specs, "{changed}: {plan:#}");
    }
}

#[test]
fn a_backend_that_only_an_unrendered_component_calls_is_reported_as_unreachable() {
    let options = ["--environment", "pullRequest"];
    let plan = plan("playwright", "backend/orders.ts", &options);
    assert_eq!(plan["selected_tests"], json!([]));
    let warnings = plan["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|warning| warning["type"] == "playwright-backend-unreachable"),
        "{plan:#}"
    );
}

/// A page that renders one component of a barrel also loads the others.
#[test]
fn a_sibling_that_acts_on_load_keeps_the_specs_of_the_barrel() {
    let options = ["--environment", "pullRequest"];
    for changed in [
        "web/widgets/beacon.tsx",
        "web/widgets/registry.ts",
        "web/widgets/banner.css",
        "backend/status.ts",
        // Built by a top-level call: `forwardRef(...)` and `Object.assign(...)`.
        "web/widgets/field.tsx",
        "web/widgets/menu.tsx",
    ] {
        let plan = plan("playwright", changed, &options);
        assert_eq!(selected(&plan), ["gauge"], "{changed}: {plan:#}");
        let warnings = plan["warnings"].as_array().unwrap();
        assert!(
            !warnings
                .iter()
                .any(|warning| warning["type"] == "playwright-backend-unreachable"),
            "{changed}: {plan:#}"
        );
    }
}

#[test]
fn a_patch_that_changes_what_loads_keeps_the_specs_of_the_barrel() {
    let options = ["--environment", "pullRequest"];
    let now = plan("playwright", "web/widgets/plain.tsx", &options);
    assert_eq!(now["selected_tests"], json!([]));
    // One patch drops a top-level statement, the other only adds an import.
    let cases: &[(&str, &str, &[&str])] = &[
        ("remove-effect.diff", "playwright", &["gauge"]),
        ("add-load.diff", "playwright", &["gauge"]),
        ("add-load.diff", "vitest", &["chip", "tag"]),
    ];
    for (patch, framework, expected) in cases {
        let patch = fixture(&format!("{framework}-barrel-components")).join(patch);
        let input = ["--diff", patch.to_str().unwrap()];
        let environment: &[&str] = match *framework {
            "playwright" => &options,
            _ => &[],
        };
        let changed = plan_input(framework, &input, environment);
        assert_eq!(selected(&changed), *expected, "{changed:#}");
    }
}
