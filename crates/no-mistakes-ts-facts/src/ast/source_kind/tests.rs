use super::*;
use std::path::PathBuf;

fn read(name: &str) -> (PathBuf, String) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/js-jsx/fixture/src")
        .join(name);
    let source = std::fs::read_to_string(&path).unwrap();
    (path, source)
}

#[track_caller]
fn parses(name: &str, symbols: bool) -> bool {
    let (path, source) = read(name);
    let allocator = Allocator::default();
    let parsed = if symbols {
        parse_symbols(&path, &allocator, &source, SourceType::ts())
    } else {
        super::super::parse(&path, &allocator, &source, source_type(&path).unwrap())
    };
    !parsed.fatal_error && parsed.diagnostics.is_empty()
}

#[test]
fn every_javascript_file_may_contain_jsx_and_typescript_only_with_its_extension() {
    for name in [
        "a.js", "a.mjs", "a.cjs", "a.jsx", "a.tsx", "a.mtsx", "a.ctsx",
    ] {
        assert!(source_type(Path::new(name)).unwrap().is_jsx(), "{name}");
    }
    for name in ["a.tsx", "a.jsx", "a.mtsx", "a.ctsx"] {
        assert!(crate::extract::is_tsx_file(Path::new(name)), "{name}");
    }
    for name in ["a.ts", "a.mts", "a.cts", "a.d.ts"] {
        assert!(!source_type(Path::new(name)).unwrap().is_jsx(), "{name}");
    }
    assert!(source_type(Path::new("a.css")).is_err());
}

#[test]
fn jsx_and_comparisons_parse_in_both_ways_of_reading() {
    for name in ["Card.js", "Page.mjs", "Legacy.cjs", "compare.js"] {
        assert!(parses(name, false), "{name}");
        assert!(parses(name, true), "{name}");
    }
}

/// The ordinary parse never read Flow. The symbols of such a file were read.
#[test]
fn symbols_of_a_file_with_flow_generics_are_still_read() {
    assert!(!parses("flow.js", false));
    assert!(parses("flow.js", true));
}

#[test]
fn a_file_that_does_not_parse_keeps_its_error() {
    assert!(!parses("Broken.js", false));
    assert!(!parses("Broken.js", true));

    let (path, source) = read("Broken.js");
    let allocator = Allocator::default();
    let parsed = parse_symbols(&path, &allocator, &source, SourceType::ts());
    let message = parsed.diagnostics[0].message.to_string();
    assert!(message.contains("JSX closing tag"), "{message}");
}
