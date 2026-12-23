use no_mistakes_dynamodb_engine::facts::DynamoOpKind;
use no_mistakes_dynamodb_engine::rust::extract_rust_file_facts;
use std::path::PathBuf;

/// Every line that starts a judged read, or sends an unresolved one, ends with `// get`, `// scan` or `// unresolved`.
fn assert_marked(file: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/rust-static-clients/src")
        .join(file);
    let source = std::fs::read_to_string(path).unwrap();
    let facts = extract_rust_file_facts(file, &source, &[]);
    assert_eq!(facts.parse_error, None, "{file}");
    let expected: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter_map(|(i, line)| Some((i + 1, line.split_once("; // ")?.1)))
        .collect();
    let mut actual: Vec<(usize, &str)> = facts
        .operations
        .iter()
        .map(|op| match op.operation {
            DynamoOpKind::GetItem => (op.line, "get"),
            DynamoOpKind::Scan => (op.line, "scan"),
            _ => (op.line, "other"),
        })
        .chain(
            facts
                .unresolved_send_lines
                .iter()
                .map(|&l| (l, "unresolved")),
        )
        .collect();
    actual.sort_unstable();
    assert_eq!(actual, expected, "{file}");
}

#[test]
fn lazy_lock_and_static_references() {
    assert_marked("lazy.rs");
}

#[test]
fn once_lock_and_once_cells() {
    assert_marked("once.rs");
}

#[test]
fn same_file_accessor_functions() {
    assert_marked("accessors.rs");
}

#[test]
fn inline_modules_and_imports() {
    assert_marked("modules.rs");
}

#[test]
fn unrecognized_forms_stay_unresolved() {
    assert_marked("unrecognized.rs");
}

#[test]
fn types_from_elsewhere_stay_unresolved() {
    assert_marked("foreign.rs");
}

#[test]
fn shadowing_names_stay_unresolved() {
    assert_marked("shadowed.rs");
}
