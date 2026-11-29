use super::tests::{call_value, dead_value, fixture_root, symbols_value};
use serde_json::json;

#[test]
fn symbol_lines_point_to_declarations_after_earlier_uses() {
    let root = fixture_root();
    for (file, name, line) in [
        ("python/greeter.py", "Greeter", 4),
        ("rustpkg/greeter.rs", "Greeter", 11),
        ("rails/greeter.rb", "Interpolated", 24),
        ("go/greet.go", "Grouped", 14),
    ] {
        let report = symbols_value(&root, file, Vec::new());
        let declaration = report["files"][0]["exports"]
            .as_array()
            .expect("exports")
            .iter()
            .find(|row| row["name"] == name)
            .unwrap_or_else(|| panic!("{file} has no declaration for {name}"));
        assert_eq!(declaration["line"], line, "{file}");
    }
}

#[test]
fn symbol_lines_exclude_declaration_examples_in_multiline_strings() {
    let root = fixture_root();
    for (file, name, ghost, line) in [
        ("php/Greeter.php", "App.Greeter", "PhpExampleOnly", 19),
        ("rails/greeter.rb", "Greeter", "RubyExampleOnly", 17),
        ("dotnet/Greeter.cs", "Greeter", "CSharpRawExampleOnly", 12),
        ("rustpkg/greeter.rs", "Greeter", "RustRawExampleOnly", 11),
        (
            "swift/Sources/App/Greeter.swift",
            "Greeter",
            "SwiftExampleOnly",
            7,
        ),
    ] {
        let report = symbols_value(&root, file, Vec::new());
        let exports = report["files"][0]["exports"].as_array().expect("exports");
        assert!(
            exports
                .iter()
                .all(|row| !row["name"].as_str().expect("name").ends_with(ghost)),
            "{file}"
        );
        let declaration = exports
            .iter()
            .find(|row| row["name"] == name)
            .expect("declaration");
        assert_eq!(declaration["line"], line, "{file}");
    }
}

#[test]
fn language_call_sites_keep_qualified_and_string_only_references() {
    let root = fixture_root();
    for (file, name, caller, line) in [
        ("php/Greeter.php", "App.Greeter", "php/Caller.php", 6),
        ("rustpkg/greeter.rs", "Greeter", "rustpkg/lib.rs", 4),
    ] {
        let dead = dead_value(&root, file, &[name, "Unused"]);
        let sites = call_value(&root, file, name);
        assert_eq!(dead["results"][0]["importerCount"], 1, "{file}");
        assert_eq!(
            sites["callSites"],
            json!([{
                "file": caller,
                "line": line,
                "referenceOnly": true,
                "argCount": 0,
                "hasSpread": false,
                "args": []
            }]),
            "{file}"
        );
    }
}
