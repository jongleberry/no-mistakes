use super::tests::{deps, element_shares, error, row, text};
use super::{Val, Vals};

#[test]
fn numeric_projections_stay_outside_closed_identifier_sets() {
    let vals: Vals = deps(&[("ROWS", vec![row("users")])]);
    for source in [
        "const OUT = [1];",
        "const OUT = ROWS.map((row) => 1);",
        "const OUT = ROWS.map((row) => [1]);",
    ] {
        assert!(
            error(source, &vals).contains("it uses syntax that is not a closed value"),
            "{source}"
        );
    }
}

#[test]
fn array_element_sharing_marks_failures_as_shared() {
    let vals = deps(&[("ROWS", vec![row("users")])]);
    let (values, shares) = element_shares(
        "const OUT = ['alone', ...ROWS.map((row) => row), ...MISSING.map((row) => row)];",
        &vals,
    );
    assert!(values
        .unwrap_err()
        .contains("MISSING is not a closed const array"));
    assert_eq!(shares, [false, true, true]);
}

#[test]
fn malformed_spreads_and_method_calls_are_named() {
    let vals = deps(&[("ROWS", vec![row("users")])]);
    let cases = [
        (
            "const OUT = [...MISSING.map((row) => row)];",
            "MISSING is not a closed const array",
        ),
        (
            "const OUT = [...'letters'];",
            "spread is not a name or an array method call",
        ),
        (
            "const OUT = [...make()()];",
            "spread is not an array method call",
        ),
        (
            "const OUT = [...ROWS.reduce((row) => row)];",
            "array method reduce is not map, flatMap or filter",
        ),
        (
            "const OUT = [...ROWS?.map((row) => row)];",
            "spread is not a name or an array method call",
        ),
        (
            "const OUT = [...ROWS.map?.((row) => row)];",
            "spread is not a name or an array method call",
        ),
        (
            "const OUT = [...ROWS.map()];",
            "map needs exactly one callback",
        ),
        (
            "const OUT = [...ROWS.map((row) => row, 1)];",
            "map needs exactly one callback",
        ),
        (
            "const OUT = [...ROWS.map(function (row) { return row; })];",
            "map callback is not an arrow function",
        ),
    ];
    for (source, expected) in cases {
        assert!(
            error(source, &vals).contains(expected),
            "{source}: expected {expected}"
        );
    }
}

#[test]
fn unsupported_destructuring_shapes_are_specific() {
    let vals = deps(&[
        ("ROWS", vec![row("users")]),
        ("TEXTS", vec![text("users")]),
        ("PAIRS", vec![Val::Arr(vec![text("users")])]),
    ]);
    let cases = [
        (
            "const OUT = ROWS.map(({ missing }) => missing);",
            "it destructures missing field missing",
        ),
        (
            "const OUT = TEXTS.map(({ table }) => table);",
            "it destructures a non-object",
        ),
        (
            "const OUT = ROWS.map(({ table, ...rest }) => table);",
            "its parameter has a rest pattern",
        ),
        (
            "const OUT = ROWS.map(({ ['table']: table }) => table);",
            "its parameter has a computed key",
        ),
        (
            "const OUT = ROWS.map(([table]) => table);",
            "it destructures a non-array",
        ),
        (
            "const OUT = PAIRS.map(([table, ...rest]) => table);",
            "its parameter has a rest pattern",
        ),
        (
            "const OUT = PAIRS.map(([table, column]) => column);",
            "it destructures missing item 1",
        ),
    ];
    for (source, expected) in cases {
        assert!(
            error(source, &vals).contains(expected),
            "{source}: expected {expected}"
        );
    }
}

#[test]
fn callback_shapes_are_validated_before_evaluation() {
    let vals = deps(&[("ROWS", vec![row("users")])]);
    let cases = [
        (
            "const OUT = ROWS.map(() => 'x');",
            "it does not take exactly one element parameter",
        ),
        (
            "const OUT = ROWS.map((row, index) => 'x');",
            "it does not take exactly one element parameter",
        ),
        (
            "const OUT = ROWS.map(({ table = 'fallback' }) => table);",
            "its parameter is not a plain name or a destructuring",
        ),
        (
            "const OUT = ROWS.map((row, ...rest) => 'x');",
            "it has a rest parameter",
        ),
        (
            "const OUT = ROWS.map(async (row) => row);",
            "it has a block body",
        ),
        (
            "const OUT = ROWS.map((row) => { return row; });",
            "it has a block body",
        ),
    ];
    for (source, expected) in cases {
        assert!(
            error(source, &vals).contains(expected),
            "{source}: expected {expected}"
        );
    }
}

#[test]
fn inline_receiver_inputs_do_not_share_rows_unless_output_contains_them() {
    let vals = deps(&[("ROWS", vec![row("users")])]);
    let (_, shares) = element_shares(
        "const OUT = [...ROWS.flatMap((row) => [row].map((item) => item.table))];",
        &vals,
    );
    assert_eq!(shares, [false]);

    let (_, shares) = element_shares(
        "const OUT = [...ROWS.flatMap((row) => [row].map((item) => item))];",
        &vals,
    );
    assert_eq!(shares, [true]);
}
