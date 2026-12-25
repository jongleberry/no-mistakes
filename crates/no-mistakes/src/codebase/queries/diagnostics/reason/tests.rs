use super::Reason;
use std::collections::BTreeSet;

/// The quoted members of `export type <name> = | "a" | "b";`.
fn union<'a>(declarations: &'a str, name: &str) -> BTreeSet<&'a str> {
    let (_, rest) = declarations
        .split_once(&format!("export type {name} ="))
        .unwrap_or_else(|| panic!("{name} is not declared"));
    let (body, _) = rest.split_once(';').expect("the union ends");
    body.split('"').skip(1).step_by(2).collect()
}

#[test]
fn every_emitted_reason_is_published() {
    let queries = include_str!("../../../../../../../packages/no-mistakes/query-types.d.ts");
    let reverse = union(queries, "QueryIncompleteReason");
    let emitted: BTreeSet<_> = Reason::ALL
        .iter()
        .filter(|reason| **reason != Reason::UnsupportedFile)
        .map(|reason| reason.as_str())
        .collect();
    assert_eq!(emitted, reverse);

    let named_file_types = [
        include_str!("../../../../../../../packages/no-mistakes/string-literal-types.d.ts"),
        include_str!("../../../../../../../packages/no-mistakes/static-call-property-types.d.ts"),
    ];
    for declarations in named_file_types {
        assert!(declarations.contains(&format!("| \"{}\"", Reason::UnsupportedFile)));
    }
}
