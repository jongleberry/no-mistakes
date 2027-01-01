use super::{fixture, plan, selected_files};

#[test]
fn php_value_resolution_preserves_case_and_both_runtime_candidates() {
    let root = fixture("php-value-resolution");
    for (changed, expected) in [
        (
            "src/Upper.php",
            vec!["tests/ImportTest.php", "tests/ReadTest.php"],
        ),
        (
            "src/Mixed.php",
            vec!["tests/MixedTest.php", "tests/QualifiedTest.php"],
        ),
        (
            "src/GlobalConstant.php",
            vec!["tests/GlobalTest.php", "tests/ReadTest.php"],
        ),
        (
            "src/GlobalFunction.php",
            vec!["tests/CallTest.php", "tests/GlobalTest.php"],
        ),
        (
            "src/LocalFunction.php",
            vec!["tests/CallTest.php", "tests/LocalTest.php"],
        ),
    ] {
        let result = plan("php", &root, changed);
        assert_eq!(selected_files(&result), expected, "{changed}: {result}");
    }
}
