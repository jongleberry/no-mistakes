use super::{layout, plan, selected_files};
use std::path::Path;

fn assert_traced(root: &Path, changed: &str, expected: &[&str]) {
    let plan = plan("python", root, changed);
    assert_eq!(selected_files(&plan), expected, "{changed}");
    assert_eq!(plan["fallback_triggered"], false, "{changed}");
    // The shared marks fixture imports Iterator under TYPE_CHECKING and
    // falls back to None when importing ujson fails.
    let warnings = ["Iterator", "json"].map(|name| serde_json::json!({
        "type": "python-import-unresolved",
        "file": "marks/conftest.py",
        "message": format!("Conditional imports do not establish a single binding for `{name}`. No reference was inferred from that binding.")
    }));
    assert_eq!(plan["warnings"], serde_json::json!(warnings), "{changed}");
}

#[test]
fn every_place_of_a_usefixtures_mark_is_followed() {
    assert_traced(
        &layout("forms"),
        "marks/conftest.py",
        &[
            "marks/test_class.py",
            "marks/test_class_mark.py",
            "marks/test_function.py",
            "marks/test_method.py",
            "marks/test_module_mark.py",
            "marks/test_module_marks.py",
            "marks/test_unittest.py",
        ],
    );
}

#[test]
fn automatic_fixtures_apply_below_their_definition() {
    let root = layout("forms");
    let nested = "automatic/nested/test_nested.py";
    assert_traced(
        &root,
        "automatic/conftest.py",
        &[nested, "automatic/test_plain.py"],
    );
    // Only the automatic fixture asks for `zone`, which this file overrides.
    assert_traced(&root, "automatic/nested/conftest.py", &[nested]);
    assert_traced(
        &root,
        "local/conftest.py",
        &["local/test_class.py", "local/test_module.py"],
    );
}
