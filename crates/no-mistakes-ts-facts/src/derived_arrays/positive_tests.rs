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
