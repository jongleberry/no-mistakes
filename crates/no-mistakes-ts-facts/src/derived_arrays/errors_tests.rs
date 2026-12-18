use super::tests::{deps, error, row};
use super::Vals;

#[test]
fn impure_and_unclosed_callback_bodies_name_the_callback() {
    let vals: Vals = deps(&[("ROWS", vec![row("users")])]);
    let cases = [
        (
            "const OUT = ROWS.map((row) => suffix(row.table));",
            "it calls a function",
        ),
        (
            "const OUT = ROWS.map((row) => new Thing());",
            "it calls a function",
        ),
        (
            "const OUT = ROWS.map((row) => globalValue);",
            "it reads `globalValue`, which is not its element",
        ),
        (
            "const OUT = ROWS.map((row) => row.table.name);",
            "it reads a field of a non-object",
        ),
        (
            "const OUT = ROWS.map((row) => row.missing);",
            "it reads missing field missing",
        ),
        (
            "const OUT = ROWS.map((row) => make().table);",
            "it calls a function",
        ),
        (
            "const OUT = ROWS.map((row) => function () {});",
            "it uses syntax that is not a closed value",
        ),
    ];
    for (source, expected) in cases {
        let message = error(source, &vals);
        assert!(message.contains("callback `(row) =>"), "{message}");
        assert!(message.contains(expected), "{message}: expected {expected}");
    }
}

#[test]
fn long_callback_snippets_are_truncated_in_errors() {
    let vals = deps(&[("ROWS", vec![row("users")])]);
    let source = "const OUT = ROWS.map((row) => row.aReallyLongFieldNameThatKeepsGoingUntilTheCallbackSnippetPassesEightyCharacters);";
    assert!(error(source, &vals).contains('…'));
}

#[test]
fn object_array_template_and_condition_errors_are_specific() {
    let vals = deps(&[("ROWS", vec![row("users")])]);
    let long = format!(
        "const OUT = ROWS.map((row) => `x${{'{}'}}`);",
        "a".repeat(300)
    );
    let cases = [
        (
            "const OUT = ROWS.map((row) => `x${row.live}`);",
            "a template part is not a closed string",
        ),
        (
            "const OUT = ROWS.map((row) => row.pages ? 'yes' : 'no');",
            "a condition or operand is not a closed boolean",
        ),
        (
            "const OUT = ROWS.map((row) => [row.table, ,]);",
            "it spreads or has a hole",
        ),
        (
            "const OUT = ROWS.map((row) => ({ ...row }));",
            "it spreads an object",
        ),
        (
            "const OUT = ROWS.map((row) => ({ ['table']: row.table }));",
            "it has a computed or special key",
        ),
    ];
    for (source, expected) in cases {
        assert!(
            error(source, &vals).contains(expected),
            "{source}: expected {expected}"
        );
    }
    assert!(error(&long, &vals).contains("it builds a string longer than 256 bytes"));
}
