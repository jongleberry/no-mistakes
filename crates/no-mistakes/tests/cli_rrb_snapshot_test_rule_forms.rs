//! Ordinary forms that these rules once passed over without a word, each with a clean twin.
use super::check_json_case::case;
use super::check_json_snapshot::assert_saved_fixture;

type Case = (&'static str, std::path::PathBuf, std::path::PathBuf);

fn storybook(label: &'static str, fixture: &str, config: &str) -> Case {
    let dir = format!("test-cases/rules/require-storybook-stories/fixture/{fixture}");
    case(label, &dir, &format!("../../configs/{config}.yml"))
}

fn rule(label: &'static str, dir: &str) -> Case {
    case(
        label,
        &format!("test-cases/rules/{dir}"),
        ".no-mistakes.yml",
    )
}

#[test]
fn storybook_wrapped_exports_need_a_story() {
    assert_saved_fixture(
        "require_storybook_stories_hoc",
        &[
            storybook("missing", "hoc", "hoc"),
            storybook("unknown_wrapper_advise", "hoc", "hoc-advise"),
            storybook("unknown_wrapper_ignore", "hoc", "hoc-ignore"),
            storybook("covered", "hoc-covered", "hoc"),
            storybook("forms", "hoc-forms", "hoc"),
        ],
    );
}

#[test]
fn storybook_required_props_select_on_their_own() {
    assert_saved_fixture(
        "require_storybook_stories_required_props",
        &[storybook(
            "alone",
            "required-props-only",
            "required-props-only",
        )],
    );
}

#[test]
fn playwright_unique_ids_name_an_empty_selector_root() {
    let dir = "test-cases/check-runner/playwright-unique-test-ids/fixture/selector-roots";
    assert_saved_fixture(
        "playwright_unique_selector_roots",
        &[
            case("default_root", dir, "default.yml"),
            case("configured_root", dir, "configured.yml"),
        ],
    );
}

#[test]
fn vitest_mapping_reports_tests_without_any_project() {
    assert_saved_fixture(
        "vitest_project_mapping_no_project",
        &[
            rule("none", "vitest-project-mapping/no-project/none"),
            rule(
                "vite_config",
                "vitest-project-mapping/no-project/vite-config",
            ),
            rule("configured", "vitest-project-mapping/no-project/configured"),
            rule(
                "unread_projects",
                "vitest-project-mapping/no-project/unread-projects",
            ),
        ],
    );
}

#[test]
fn vitest_correspondence_needs_a_source_with_the_name_of_the_test() {
    assert_saved_fixture(
        "vitest_test_correspondence_index",
        &[
            rule(
                "fail",
                "vitest-test-correspondence/fixture/index-neighbour-fail",
            ),
            rule(
                "pass",
                "vitest-test-correspondence/fixture/index-neighbour-pass",
            ),
        ],
    );
}
