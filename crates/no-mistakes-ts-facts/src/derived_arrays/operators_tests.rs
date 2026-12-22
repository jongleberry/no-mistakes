use super::tests::{deps, error, evaluate, evaluate_lenient, object, row, text};
use super::{Val, Vals};

#[test]
fn logical_operators_short_circuit_and_reject_nullish_coalescing() {
    let vals = deps(&[
        (
            "ROWS",
            vec![object(&[
                ("kind", text("other")),
                ("live", Val::Bool(true)),
            ])],
        ),
        ("EMPTY", vec![object(&[("kind", text("users"))])]),
    ]);
    assert_eq!(
        evaluate(
            "const OUT = ROWS.filter((row) => row.kind === 'users' || row.live);",
            &vals,
        ),
        Ok(vec![object(&[
            ("kind", text("other")),
            ("live", Val::Bool(true))
        ])])
    );
    assert_eq!(
        evaluate(
            "const OUT = EMPTY.filter((row) => row.kind === 'users' && row.live);",
            &vals,
        )
        .unwrap_err(),
        "callback `(row) => row.kind === 'users' && row.live` is not pure: it reads missing field live"
    );
    assert!(
        error("const OUT = ROWS.filter((row) => row.kind ?? true);", &vals)
            .contains("it uses `??`")
    );
    assert!(
        error("const OUT = ROWS.filter((row) => row.kind && true);", &vals)
            .contains("a condition or operand is not a closed boolean")
    );
}

#[test]
fn comparisons_cover_strings_booleans_numbers_and_type_errors() {
    let vals = deps(&[("ROWS", vec![row("users")])]);
    assert_eq!(
        evaluate(
            "const OUT = ROWS.filter((row) => row.table !== 'audit' && row.live === true && row.pages === 2);",
            &vals,
        ),
        Ok(vec![row("users")])
    );
    let cases = [
        (
            "const OUT = ROWS.filter((row) => row.pages === '2');",
            "a comparison is not between closed values",
        ),
        (
            "const OUT = ROWS.filter((row) => row.pages > 1);",
            "it uses an operator other than === or !==",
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
fn filter_results_use_closed_boolean_or_string_truthiness() {
    let vals = deps(&[(
        "ROWS",
        vec![
            object(&[("table", text("users")), ("empty", text(""))]),
            object(&[("table", text("orders")), ("empty", text("yes"))]),
        ],
    )]);
    assert_eq!(
        evaluate(
            "const OUT = ROWS.filter((row) => row.empty).map((r) => r.table);",
            &vals
        ),
        Ok(vec![text("orders")])
    );
    assert!(error("const OUT = ROWS.filter((row) => row);", &vals)
        .contains("does not return a closed boolean"));
}

#[test]
fn conditional_alternates_invalid_escapes_and_large_literals_are_bounded() {
    let vals = deps(&[(
        "ROWS",
        vec![object(&[
            ("table", text("users")),
            ("live", Val::Bool(false)),
        ])],
    )]);
    assert_eq!(
        evaluate(
            "const OUT = ROWS.map((row) => row.live ? 'live' : 'offline');",
            &vals
        ),
        Ok(vec![text("offline")])
    );
    assert!(
        evaluate_lenient(r"const OUT = ROWS.map((row) => `\u{110000}`);", &vals,)
            .unwrap_err()
            .contains("it has an invalid escape")
    );

    let literals = std::iter::repeat_n("'x'", 4097)
        .collect::<Vec<_>>()
        .join(",");
    assert!(
        error(&format!("const OUT = [{literals}];"), &Vals::default())
            .contains("more than 4096 members")
    );
}

#[test]
fn oversized_callback_values_and_member_counts_are_bounded() {
    let mut large = text("leaf");
    for _ in 0..260 {
        large = Val::Arr(vec![large]);
    }
    large = object(&[("nested", large)]);
    let vals = deps(&[("ROWS", vec![large])]);
    assert!(error("const OUT = ROWS.map((row) => row);", &vals)
        .contains("builds a value that is too large"));

    let vals = deps(&[(
        "ROWS",
        std::iter::repeat_with(|| text("x")).take(4097).collect(),
    )]);
    assert!(error("const OUT = ROWS.map((row) => row);", &vals).contains("more than 4096 members"));
}
