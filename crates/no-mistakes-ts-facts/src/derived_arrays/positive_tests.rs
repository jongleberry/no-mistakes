use super::tests::{deps, error, evaluate, object, row, text};
use super::Val;

#[test]
fn nested_pure_derivations_project_closed_rows() {
    let vals = deps(&[("ROWS", vec![row("users")])]);
    let source = r#"const IDS = [
  ...ROWS
    .filter((row) => row.live && row.kind === 'public')
    .flatMap((row) => [row.table, `${row.table}_ids`])
    .map((table) => table),
] as const;"#;
    assert_eq!(
        evaluate(source, &vals),
        Ok(vec![text("users"), text("users_ids")])
    );
}

#[test]
fn nested_callbacks_close_over_outer_array_elements() {
    let vals = deps(&[(
        "GROUPS",
        vec![Val::Arr(vec![object(&[("name", text("alpha"))])])],
    )]);
    let source = "const NAMES = [...GROUPS.flatMap((rows) => rows.map((row) => row.name))];";
    assert_eq!(evaluate(source, &vals), Ok(vec![text("alpha")]));

    let vals = deps(&[("GROUPS", vec![text("not-an-array")])]);
    assert!(error(source, &vals).contains("rows is not an array"));
}

#[test]
fn destructured_parameters_bind_object_fields_and_array_items() {
    let vals = deps(&[
        ("ROWS", vec![row("users")]),
        ("PAIRS", vec![Val::Arr(vec![text("users"), text("id")])]),
    ]);
    assert_eq!(
        evaluate(
            "const OUT = ROWS.map(({ table, live }) => live ? table : 'offline');",
            &vals,
        ),
        Ok(vec![text("users")])
    );
    assert_eq!(
        evaluate(
            "const OUT = PAIRS.map(([table, column]) => `${table}.${column}`);",
            &vals,
        ),
        Ok(vec![text("users.id")])
    );
}

#[test]
fn conditions_numbers_and_object_projection_are_evaluated() {
    let vals = deps(&[(
        "ROWS",
        vec![
            row("users"),
            object(&[
                ("table", text("archive")),
                ("kind", text("archived")),
                ("live", Val::Bool(false)),
                ("pages", Val::Num(3.0)),
            ]),
        ],
    )]);
    let source = r#"const OUT = ROWS
  .filter((row) => row.pages === 2 || !(row.kind === 'archived'))
  .map((row) => row.live ? { table: 'fallback', table: row.table, pages: row.pages } : 'offline');"#;
    assert_eq!(
        evaluate(source, &vals),
        Ok(vec![object(&[
            ("table", text("users")),
            ("pages", Val::Num(2.0)),
        ])])
    );
}

#[test]
fn direct_literals_and_filter_false_are_closed_values() {
    let vals = deps(&[("ROWS", vec![row("users"), row("audit")])]);
    assert_eq!(
        evaluate(
            "const OUT = ['literal', true, ...ROWS.filter((row) => row.table !== 'audit')];",
            &vals,
        ),
        Ok(vec![
            text("literal"),
            Val::Bool(true),
            object(&[
                ("table", text("users")),
                ("kind", text("public")),
                ("live", Val::Bool(true)),
                ("pages", Val::Num(2.0)),
            ]),
        ])
    );
}

#[test]
fn an_expression_may_be_a_derivation_without_an_array_literal() {
    let vals = deps(&[("ROWS", vec![row("users")])]);
    assert_eq!(
        evaluate("const OUT = ROWS.map((row) => row.table);", &vals),
        Ok(vec![text("users")])
    );
}

#[test]
fn flat_map_concatenates_scalar_results() {
    let vals = deps(&[("ROWS", vec![row("users")])]);
    assert_eq!(
        evaluate("const OUT = ROWS.flatMap((row) => row.table);", &vals),
        Ok(vec![text("users")])
    );
}

#[test]
fn inline_array_literals_are_method_receivers() {
    let vals = deps(&[]);
    assert_eq!(
        evaluate("const OUT = ['p', 'q'].map((p) => p);", &vals),
        Ok(vec![text("p"), text("q")])
    );
    assert_eq!(
        evaluate("const OUT = (['p', 'q'] as const).map((p) => p);", &vals),
        Ok(vec![text("p"), text("q")])
    );
    assert_eq!(
        evaluate(
            "const OUT = (['p', 'q'] satisfies readonly string[]).filter((p) => p === 'p');",
            &vals,
        ),
        Ok(vec![text("p")])
    );
}

#[test]
fn inline_array_literals_may_spread_named_arrays() {
    let vals = deps(&[("BASE", vec![text("p")])]);
    assert_eq!(
        evaluate("const OUT = [...BASE, 'q'].map((p) => p);", &vals),
        Ok(vec![text("p"), text("q")])
    );
}

#[test]
fn nested_derivations_may_map_over_inline_array_literals() {
    let vals = deps(&[]);
    let source =
        "const OUT = ['x', 'y'].flatMap((a) => (['p', 'q'] as const).map((p) => `${a}-${p}`));";
    assert_eq!(
        evaluate(source, &vals),
        Ok(vec![text("x-p"), text("x-q"), text("y-p"), text("y-q")])
    );
}

#[test]
fn inline_array_literal_elements_may_close_over_outer_elements() {
    let vals = deps(&[]);
    let source = "const OUT = ['x'].flatMap((a) => [a, 'q'].map((p) => `${a}-${p}`));";
    assert_eq!(evaluate(source, &vals), Ok(vec![text("x-x"), text("x-q")]));
}

#[test]
fn null_and_unary_numeric_metadata_evaluate_and_compare_cleanly() {
    let vals = deps(&[]);
    let source = "const OUT = [{ table: 'a', priority: -1, boost: +5, archivedAt: null }, { table: 'b', priority: 2, boost: 0, archivedAt: 'done' }] as const;";
    assert_eq!(
        evaluate(source, &vals),
        Ok(vec![
            object(&[
                ("table", text("a")),
                ("priority", Val::Num(-1.0)),
                ("boost", Val::Num(5.0)),
                ("archivedAt", Val::Null),
            ]),
            object(&[
                ("table", text("b")),
                ("priority", Val::Num(2.0)),
                ("boost", Val::Num(0.0)),
                ("archivedAt", text("done")),
            ]),
        ])
    );

    let vals = deps(&[(
        "ROWS",
        vec![
            object(&[("table", text("a")), ("archivedAt", Val::Null)]),
            object(&[("table", text("b")), ("archivedAt", text("yes"))]),
        ],
    )]);
    assert_eq!(
        evaluate(
            "const OUT = ROWS.filter((row) => row.archivedAt === null).map((row) => row.table);",
            &vals,
        ),
        Ok(vec![text("a")])
    );
    assert_eq!(
        evaluate(
            "const OUT = ROWS.filter((row) => row.archivedAt !== null).map((row) => row.table);",
            &vals,
        ),
        Ok(vec![text("b")])
    );
    assert!(error("const OUT = [null];", &vals).contains("not a closed value"));
    assert!(error("const OUT = [~1];", &vals).contains("not a closed value"));
    assert!(error("const OUT = [-'a'];", &vals).contains("not a closed value"));
}
