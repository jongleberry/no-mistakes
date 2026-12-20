use super::{fixture, plan, selected_files};

#[test]
fn test_plan_python_fixture_import_and_provider() {
    let root = fixture("python-test-plan")
        .ancestors()
        .nth(3)
        .unwrap()
        .join("language-parity/go-python");
    let helper = plan("python", &root, "studio/tones/palette.py");
    assert_eq!(helper["fallback_triggered"], false);
    assert_eq!(
        selected_files(&helper),
        ["studio/test_direct.py", "studio/test_fixture.py"]
    );
    let provider = plan("python", &root, "studio/conftest.py");
    assert_eq!(provider["fallback_triggered"], false);
    assert_eq!(selected_files(&provider), ["studio/test_fixture.py"]);
}

#[test]
fn test_plan_python_fixture_override_uses_requesting_scope() {
    let root = fixture("python-fixture-scope");
    let outer = plan("python", &root, "ink/conftest.py");
    assert_eq!(
        selected_files(&outer),
        ["ink/nested/test_chain.py", "ink/other/test_inherited.py"]
    );
    let nested = plan("python", &root, "ink/nested/conftest.py");
    assert_eq!(
        selected_files(&nested),
        ["ink/nested/test_chain.py", "ink/nested/test_override.py"]
    );
    assert!(nested["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| {
            warning["type"] == "python-fixture-unanalyzable"
                && warning["file"] == "ink/other/test_broken.py"
        }));
}
