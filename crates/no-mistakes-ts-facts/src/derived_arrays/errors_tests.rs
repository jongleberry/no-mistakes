use super::tests::{deps, error, evaluate, row};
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

#[test]
fn nested_derivations_stop_at_a_shared_invocation_budget() {
    let vals = deps(&[("ROWS", (0..64).map(|_| row("users")).collect::<Vec<_>>())]);
    // Five nested flatMaps over 64 rows would multiply past a billion
    // callback invocations; empty results keep every member cap irrelevant.
    let source = "const OUT = ROWS.flatMap((a) => ROWS.flatMap((b) => ROWS.flatMap((c) => ROWS.flatMap((d) => ROWS.flatMap((e) => [])))));";
    let message = error(source, &vals);
    assert!(
        message.contains("too many callback invocations"),
        "{message}"
    );
    assert!(!message.contains("is not pure"), "{message}");
}

#[test]
fn the_invocation_budget_preserves_small_nested_projections() {
    let vals = deps(&[("ROWS", (0..8).map(|_| row("users")).collect::<Vec<_>>())]);
    let source = "const OUT = ROWS.flatMap((a) => ROWS.flatMap((b) => ROWS.flatMap((c) => a.live ? [`${a.table}${b.table}${c.kind}`] : [])));";
    assert_eq!(evaluate(source, &vals).map(|values| values.len()), Ok(512));
}

#[test]
fn impure_inline_receiver_callbacks_name_the_callback() {
    let vals = deps(&[]);
    let cases = [
        (
            "const OUT = ['p'].map((p) => suffix(p));",
            "it calls a function",
        ),
        (
            "const OUT = [{ name: 'feed' }].map((row) => row.name = 'archive');",
            "it uses syntax that is not a closed value",
        ),
    ];
    for (source, expected) in cases {
        let message = error(source, &vals);
        assert!(message.contains("callback `"), "{message}");
        assert!(message.contains(expected), "{message}: expected {expected}");
    }
}

#[test]
fn receiver_errors_name_the_receiver_instead_of_a_spread() {
    let vals = deps(&[]);
    let cases = [
        (
            "const OUT = 'letters'.map((letter) => letter);",
            "string literal receiver `'letters'`",
        ),
        (
            "const OUT = { rows: [] }.map((row) => row);",
            "object literal receiver `{ rows: [] }`",
        ),
        (
            "const OUT = make().map((row) => row);",
            "call expression receiver `make()`",
        ),
        (
            "const OUT = (1).map((row) => row);",
            "numeric literal receiver `(1)`",
        ),
        (
            "const OUT = (true).map((row) => row);",
            "boolean literal receiver `(true)`",
        ),
        (
            "const OUT = (null).map((row) => row);",
            "null literal receiver `(null)`",
        ),
        (
            "const OUT = `letters`.map((letter) => letter);",
            "template literal receiver ``letters``",
        ),
        (
            "const OUT = (false ? [] : []).map((row) => row);",
            "conditional expression receiver `(false ? [] : [])`",
        ),
        (
            "const OUT = (ROWS?.rows).map((row) => row);",
            "optional chain receiver `(ROWS?.rows)`",
        ),
        (
            "const OUT = ROWS.rows.map((row) => row);",
            "member expression receiver `ROWS.rows`",
        ),
        (
            "const OUT = new Rows().map((row) => row);",
            "new expression receiver `new Rows()`",
        ),
        (
            "const OUT = (rows = []).map((row) => row);",
            "expression receiver `(rows = [])`",
        ),
    ];
    for (source, expected) in cases {
        let message = error(source, &vals);
        assert!(message.contains(expected), "{message}: expected {expected}");
        assert!(!message.contains("spread"), "{message}");
    }
}
