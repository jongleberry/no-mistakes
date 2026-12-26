use super::super::constants::{static_text, Constants};
use super::{argument_values, is_static_package};
use crate::codebase::swift::manifest::read::argument_list;
use crate::codebase::swift::source::parse_tree;

/// Whether `.package` with a URL and this argument is static.
fn is_static_with(argument: &str) -> bool {
    let call = format!(".package(url: \"https://example.invalid/core.git\", {argument})");
    let tree = parse_tree(&call);
    is_static_package(argument_list(&tree, ".package".len()).unwrap(), &call)
}

#[test]
fn versions_without_a_label_must_be_literals() {
    for argument in [
        r#".exact("1.0.0" + suffix)"#,
        r#".exact("1.0.\(patch)")"#,
        ".branch(branch)",
        r#".revision("a\(b)")"#,
        ".upToNextMajor(from: version)",
        r#""1.0.0"..<next"#,
        r#"first..."2.0.0""#,
        "requirement",
    ] {
        assert!(!is_static_with(argument), "{argument}");
    }
    for argument in [
        r#".exact("1.0.0")"#,
        ".exact(Version(1, 0, 0))",
        r#".branch("main")"#,
        r#".revision("abc123")"#,
        r#".upToNextMinor(from: "1.2.0")"#,
        r#""1.0.0"..<"2.0.0""#,
        r#""1.0.0"..."1.5.0""#,
        "// the \\(only) source\n .exact(\"1.0.0\")",
        r#""1.0.0"..<"2.0.0","#,
        r#"Version(1, 0, 0)..<Version(2, 0, 0)"#,
        "traits: [extra]",
    ] {
        assert!(is_static_with(argument), "{argument}");
    }
}

#[test]
fn registry_ids_escapes_and_version_arrays_require_literal_values() {
    let changes = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-versioned-plan/fixture/changes");
    for (file, expected) in [
        ("core-literal-requirements.swift", true),
        ("core-computed-requirements.swift", false),
    ] {
        let source = std::fs::read_to_string(changes.join(file)).unwrap();
        let tree = parse_tree(&source);
        let calls = source.match_indices(".package(").map(|(start, _)| {
            let args = argument_list(&tree, start + ".package".len()).unwrap();
            is_static_package(args, &source)
        });
        assert_eq!(calls.collect::<Vec<_>>(), [expected; 3], "{file}");
        let path = source.find("(path:").unwrap();
        let args = argument_list(&tree, path).unwrap();
        let value = argument_values(args, &source)[0].1;
        assert_eq!(static_text(value, &source, &Constants::new()), None);
    }
}

#[test]
fn a_long_url_is_still_a_literal() {
    let call = format!(".package(url: \"https://{}\")", "a".repeat(400));
    let tree = parse_tree(&call);
    let arguments = argument_list(&tree, ".package".len()).unwrap();
    assert!(is_static_package(arguments, &call));
}
