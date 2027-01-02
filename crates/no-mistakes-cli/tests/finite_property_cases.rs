use super::{check_json_case::case, check_json_snapshot::assert_saved_fixture};

type Case = (&'static str, std::path::PathBuf, std::path::PathBuf);

fn rule(label: &'static str, dir: &str, config: &str) -> Case {
    case(label, &format!("test-cases/rules/{dir}"), config)
}

#[test]
fn finite_property_nested() {
    let cases = [rule(
        "nested-array",
        "finite-set-consistency/nested-array",
        ".no-mistakes.yml",
    )];
    assert_saved_fixture("finite_property_nested", &cases);
}

#[test]
fn finite_property_generic() {
    let cases = [rule(
        "generic-array",
        "finite-set-consistency/generic-array",
        ".no-mistakes.yml",
    )];
    assert_saved_fixture("finite_property_generic", &cases);
}

#[test]
fn finite_property_intersection() {
    let cases = [rule(
        "imported-intersection",
        "finite-set-consistency/imported-intersection",
        ".no-mistakes.yml",
    )];
    assert_saved_fixture("finite_property_intersection", &cases);
}
