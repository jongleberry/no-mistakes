use super::tests::{deps, element_shares, error, row};
use super::Vals;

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
            "const OUT = ROWS.map(({ table }) => table);",
            "its parameter is not a plain name",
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
