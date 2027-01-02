use super::{report, selected_files};
use serde_json::json;

fn assert_selection_with_warnings(
    name: &str,
    changed: &str,
    expected: &[&str],
    allow_dynamic_read: bool,
) {
    for checks in [false, true] {
        let result = report(name, changed, checks);
        if !allow_dynamic_read {
            assert_eq!(result["warnings"], json!([]), "{name} {changed}: {result}");
        }
        if checks {
            let mut actual: Vec<&str> = result["checks"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|check| check["files"].as_array().unwrap())
                .map(|file| file.as_str().unwrap())
                .collect();
            actual.sort_unstable();
            actual.dedup();
            assert_eq!(actual, expected, "{name} {changed}: {result}");
        } else {
            assert_eq!(
                result["fallback_triggered"], false,
                "{name} {changed}: {result}"
            );
            assert_eq!(
                selected_files(&result),
                expected,
                "{name} {changed}: {result}"
            );
        }
    }
}

fn assert_selection(name: &str, changed: &str, expected: &[&str]) {
    assert_selection_with_warnings(name, changed, expected, false);
}

#[test]
fn shape_1_local_function_and_arrow_builders_narrow_to_importing_story() {
    let name = "vitest-storybook-alias-local-call";
    for (changed, story) in [
        ("src/components/CardDetail.tsx", "src/Card.stories.tsx"),
        ("mocks/card-stub.tsx", "src/Card.stories.tsx"),
        ("src/components/BannerDetail.tsx", "src/Banner.stories.tsx"),
        ("mocks/banner-stub.tsx", "src/Banner.stories.tsx"),
    ] {
        assert_selection(name, changed, &[story]);
    }
}

#[test]
fn shape_2_imported_const_arrow_and_reexport_narrow_to_importing_story() {
    let name = "vitest-storybook-alias-imported";
    for (changed, story) in [
        ("src/components/CardDetail.tsx", "src/Card.stories.tsx"),
        ("mocks/card-stub.tsx", "src/Card.stories.tsx"),
        ("src/components/BannerDetail.tsx", "src/Banner.stories.tsx"),
        ("mocks/banner-stub.tsx", "src/Banner.stories.tsx"),
        ("src/components/PanelDetail.tsx", "src/Panel.stories.tsx"),
        ("mocks/panel-stub.tsx", "src/Panel.stories.tsx"),
    ] {
        assert_selection(name, changed, &[story]);
    }
}

#[test]
fn shape_3_alias_push_narrows_to_importing_story() {
    let name = "vitest-storybook-alias-push";
    for changed in ["src/components/CardDetail.tsx", "mocks/card-stub.tsx"] {
        assert_selection(name, changed, &["src/Card.stories.tsx"]);
    }
}

#[test]
fn shape_4_local_const_alias_and_returned_config_narrow_to_importing_story() {
    let name = "vitest-storybook-alias-local-const";
    for changed in ["src/components/CardDetail.tsx", "mocks/card-stub.tsx"] {
        assert_selection(name, changed, &["src/Card.stories.tsx"]);
    }
}

#[test]
fn shape_6_async_function_and_const_shorthand_narrow_to_importing_story() {
    let name = "vitest-storybook-alias-fn-forms";
    for (changed, story) in [
        ("src/components/CardDetail.tsx", "src/Card.stories.tsx"),
        ("mocks/card-stub.tsx", "src/Card.stories.tsx"),
        ("src/components/BannerDetail.tsx", "src/Banner.stories.tsx"),
        ("mocks/banner-stub.tsx", "src/Banner.stories.tsx"),
    ] {
        assert_selection(name, changed, &[story]);
    }
}

#[test]
fn shape_5_unread_control_flow_keeps_resource_edge_and_selects_all_stories() {
    let name = "vitest-storybook-alias-unread-control-flow";
    for (changed, expected) in [
        (
            "src/components/CardDetail.tsx",
            &["src/Button.stories.tsx", "src/Card.stories.tsx"][..],
        ),
        (
            "src/components/BannerDetail.tsx",
            &["src/Banner.stories.tsx", "src/Button.stories.tsx"][..],
        ),
        (
            "src/components/PanelDetail.tsx",
            &["src/Button.stories.tsx", "src/Panel.stories.tsx"][..],
        ),
    ] {
        assert_selection(name, changed, expected);
    }
}

#[test]
fn shape_7_resolve_object_assignment_keeps_resource_edge_and_selects_all_stories() {
    let name = "vitest-storybook-alias-resolve-assign";
    for changed in ["src/components/CardDetail.tsx", "mocks/card-stub.tsx"] {
        assert_selection(
            name,
            changed,
            &["src/Button.stories.tsx", "src/Card.stories.tsx"],
        );
    }
}

#[test]
fn shape_8_unread_find_keeps_its_edge_while_readable_sibling_narrows() {
    let name = "vitest-storybook-alias-unread-find";
    let all = &[
        "src/Banner.stories.tsx",
        "src/Button.stories.tsx",
        "src/Card.stories.tsx",
        "src/Panel.stories.tsx",
    ];
    assert_selection(name, "src/components/CardDetail.tsx", all);
    assert_selection(name, "src/components/BannerDetail.tsx", all);
    assert_selection(
        name,
        "src/components/PanelDetail.tsx",
        &["src/Panel.stories.tsx"],
    );
}

#[test]
fn shape_9_non_alias_find_replacement_object_keeps_resource_edge_and_selects_all_stories() {
    let name = "vitest-storybook-alias-non-alias-object";
    for changed in ["src/components/CardDetail.tsx", "mocks/card-stub.tsx"] {
        assert_selection_with_warnings(
            name,
            changed,
            &["src/Button.stories.tsx", "src/Card.stories.tsx"],
            true,
        );
    }
}
