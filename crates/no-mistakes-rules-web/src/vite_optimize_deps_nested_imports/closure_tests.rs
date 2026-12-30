use super::closure::is_script_module;
use std::path::Path;

#[test]
fn script_modules_are_javascript_and_typescript_extensions_only() {
    for extension in ["js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx"] {
        assert!(is_script_module(Path::new(&format!("index.{extension}"))));
    }
    assert!(!is_script_module(Path::new("styles.css")));
    assert!(!is_script_module(Path::new("data.json")));
    assert!(!is_script_module(Path::new("mark.svg")));
    assert!(!is_script_module(Path::new("app.wasm")));
    assert!(!is_script_module(Path::new("notes")));
}
