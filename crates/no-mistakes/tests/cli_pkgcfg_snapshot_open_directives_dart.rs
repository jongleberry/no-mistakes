use super::check_json_case::case;
use super::check_json_snapshot::assert_saved_fixture;

#[test]
fn dart_directives_that_lead_nowhere_json_matches_snapshot() {
    let dependencies = "test-cases/codebase-analysis/open-directives-dart/fixture";
    let correspondence = "test-cases/rules/test-correspondence/open-directives-dart";
    assert_saved_fixture(
        "open_directives_dart",
        &[
            case("report", dependencies, ".no-mistakes.yml"),
            case("advise", dependencies, "advise.yml"),
            case("ignore", dependencies, "ignore.yml"),
            case("exceptions", dependencies, "exceptions.yml"),
            case("test_correspondence", correspondence, ".no-mistakes.yml"),
        ],
    );
}
