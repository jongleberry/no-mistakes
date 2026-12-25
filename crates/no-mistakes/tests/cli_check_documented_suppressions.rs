//! Each suppression or fix that a rule page prints works at the place the page
//! names (#8801). `reported` and `suppressed` hold the same project without and
//! with them.

use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_checked};
use std::path::PathBuf;

fn saved(path: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
}

fn case(name: &'static str) -> (&'static str, PathBuf, PathBuf) {
    let root = saved("fixtures/check/documented-suppressions").join(name);
    (name, root.clone(), root.join(".no-mistakes.yml"))
}

#[test]
fn findings_are_on_the_line_a_suppression_can_name() {
    let manifests = saved("test-cases/rules/package-json-nested-workspace-coverage");
    let config = |name: &str| manifests.join("configs").join(name);
    assert_saved_fixture(
        "documented_suppressions_reported",
        &[
            case("reported"),
            (
                "invalid-utf8-manifest",
                manifests.clone(),
                config("invalid-utf8.yml"),
            ),
            (
                "unparsed-manifest-out-of-scope",
                manifests.clone(),
                config("unparsed-out-of-scope.yml"),
            ),
        ],
    );
}

#[test]
fn documented_suppressions_leave_no_finding_and_no_advisory() {
    assert_saved_fixture_checked(
        "documented_suppressions_suppressed",
        &[case("suppressed")],
        &[],
        true,
        &[],
        &mut |_| {},
    );
}
