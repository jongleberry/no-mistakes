use super::{report, selected_files};
use serde_json::json;

const ALL_FOUR: &[&str] = &[
    "src/Banner.stories.tsx",
    "src/Button.stories.tsx",
    "src/Card.stories.tsx",
    "src/Panel.stories.tsx",
];

fn assert_stories(name: &str, changed: &str, expected: &[&str]) {
    let result = report(name, changed, false);
    assert_eq!(result["warnings"], json!([]), "{name} {changed}: {result}");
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

#[test]
fn shared_helper_keeps_resource_edge_for_project_that_did_not_read_it() {
    let name = "vitest-storybook-alias-shared-helper";
    assert_stories(name, "mocks/card-stub.tsx", ALL_FOUR);
    assert_stories(name, "src/components/CardDetail.tsx", ALL_FOUR);
}

#[test]
fn shared_replacement_const_keeps_resource_edge_for_unread_and_non_alias_uses() {
    let name = "vitest-storybook-alias-shared-const";
    assert_stories(name, "mocks/card-stub.tsx", ALL_FOUR);
    assert_stories(name, "mocks/banner-stub.tsx", ALL_FOUR);
}

#[test]
fn unwalked_importer_alias_keeps_resource_edge() {
    let name = "vitest-storybook-alias-unwalked-importer";
    assert_stories(name, "mocks/card-stub.tsx", ALL_FOUR);
    assert_stories(name, "src/components/CardDetail.tsx", ALL_FOUR);
}

#[test]
fn partial_map_with_dynamic_element_keeps_resource_edge() {
    let name = "vitest-storybook-alias-partial-map";
    assert_stories(name, "mocks/card-stub.tsx", ALL_FOUR);
    assert_stories(name, "src/components/CardDetail.tsx", ALL_FOUR);
}

#[test]
fn grouped_unanchored_regex_preserves_suffix_and_narrows() {
    let name = "vitest-storybook-alias-grouped-regex";
    assert_stories(name, "mocks/components/Card.tsx", &["src/Card.stories.tsx"]);
    assert_stories(
        name,
        "src/components/CardDetail.tsx",
        &["src/Card.stories.tsx"],
    );
}

#[test]
fn reassigned_let_and_non_vite_bindings_keep_resource_edges() {
    let name = "vitest-storybook-alias-binding-checks";
    assert_stories(
        name,
        "mocks/card-stub.tsx",
        &["src/Button.stories.tsx", "src/Card.stories.tsx"],
    );
    assert_stories(
        name,
        "mocks/banner-stub.tsx",
        &["src/Banner.stories.tsx", "src/Button.stories.tsx"],
    );
    assert_stories(
        name,
        "mocks/panel-stub.tsx",
        &["src/Button.stories.tsx", "src/Panel.stories.tsx"],
    );
}

#[test]
fn declared_exported_vite_final_tracks_config_param_and_narrows() {
    assert_stories(
        "vitest-storybook-alias-declared-fn",
        "mocks/card-stub.tsx",
        &["src/Card.stories.tsx"],
    );
}
