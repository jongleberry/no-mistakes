use super::{fixture, plan, selected_files};

#[path = "pytest_users.rs"]
mod users;

#[test]
fn test_plan_python_fixture_import_and_provider() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/language-parity/go-python");
    let helper = plan("python", &root, "studio/tones/palette.py");
    let direct = "studio/test_direct.py";
    let injected = "studio/test_fixture.py";
    assert_eq!(helper["fallback_triggered"], false);
    assert_eq!(selected_files(&helper), [direct, injected]);
    let provider = plan("python", &root, "studio/conftest.py");
    assert_eq!(provider["fallback_triggered"], false);
    assert_eq!(selected_files(&provider), [injected]);
}

#[test]
fn test_plan_python_fixture_override_uses_requesting_scope() {
    let root = fixture("python-fixture-scope");
    let outer = plan("python", &root, "ink/conftest.py");
    let nested = plan("python", &root, "ink/nested/conftest.py");
    let chain = "ink/nested/test_chain.py";
    let inherited = "ink/other/test_inherited.py";
    let overridden = "ink/nested/test_override.py";
    let traced: Vec<_> = outer["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|test| test["reasons"][0]["via"][0] != "native source fallback")
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        traced,
        [
            chain,
            inherited,
            "ink/other/test_unpack.py",
            "ink/test_database.py"
        ]
    );
    // `ink/other/test_broken.py` cannot say which fixtures it uses.
    assert_eq!(outer["fallback_triggered"], true);
    assert_eq!(selected_files(&outer).len(), 8);
    assert_eq!(selected_files(&nested), [chain, overridden]);
    assert_eq!(nested["fallback_triggered"], false);
    let warning = &nested["warnings"][0];
    assert_eq!(warning["type"], "python-fixture-unanalyzable");
    assert_eq!(warning["file"], "ink/other/test_broken.py");
    assert_eq!(nested["warnings"][1]["file"], "ink/other/test_dynamic.py");
}

#[test]
fn unpacked_fixture_options_warn_without_shadowing_the_provider() {
    let outer = plan(
        "python",
        &fixture("python-fixture-scope"),
        "ink/conftest.py",
    );
    let file = "ink/other/test_unpack.py";
    assert!(selected_files(&outer).contains(&file));
    assert!(
        outer["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "python-fixture-unanalyzable" && warning["file"] == file
        }),
        "{outer}"
    );
}
