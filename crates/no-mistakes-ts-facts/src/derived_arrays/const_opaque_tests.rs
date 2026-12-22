use super::{array_values, expression_values, Ctx, StrPart, Val, Vals};
use crate::fx::{FxHashMap, FxHashSet};
use oxc_allocator::Allocator;
use oxc_ast::ast::{Declaration, Expression, Statement};
use oxc_parser::Parser;
use oxc_span::SourceType;

fn eval_with(
    source: &str,
    vals: &Vals,
    consts: &FxHashMap<String, String>,
    imports: &FxHashSet<String>,
) -> Result<Vec<Val>, String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let init = parsed
        .program
        .body
        .iter()
        .find_map(|stmt| match stmt {
            Statement::VariableDeclaration(v) => v.declarations[0].init.as_ref(),
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::VariableDeclaration(v) => v.declarations[0].init.as_ref(),
                _ => None,
            },
            _ => None,
        })
        .unwrap();
    let ctx = Ctx::new(vals, source)
        .with_const_strings(consts)
        .with_import_names(imports);
    match init {
        Expression::ArrayExpression(array) => array_values(array, &ctx),
        other => expression_values(other, &ctx),
    }
}

#[test]
fn const_strings_and_imported_names_expand_in_derived_templates() {
    let mut vals = Vals::default();
    vals.insert(
        "TABLES".into(),
        vec![Val::Str("alpha".into()), Val::Str("beta".into())],
    );
    let mut consts = FxHashMap::default();
    consts.insert("LOCAL".into(), ", local_cte AS (SELECT 1)".into());
    let mut imports = FxHashSet::default();
    imports.insert("REMOTE".into());

    let local = eval_with(
        "const PLANS = TABLES.map((t) => ({ table: t, tail: t === 'alpha' ? `)${LOCAL}` : ')' }));",
        &vals,
        &consts,
        &imports,
    )
    .unwrap();
    assert_eq!(
        local,
        vec![
            Val::Obj(vec![
                ("table".into(), Val::Str("alpha".into())),
                ("tail".into(), Val::Str("), local_cte AS (SELECT 1)".into())),
            ]),
            Val::Obj(vec![
                ("table".into(), Val::Str("beta".into())),
                ("tail".into(), Val::Str(")".into())),
            ]),
        ]
    );

    let remote = eval_with(
        "const PLANS = TABLES.map((t) => ({ table: t, tail: t === 'alpha' ? `)${REMOTE}` : ')' }));",
        &vals,
        &consts,
        &imports,
    )
    .unwrap();
    assert_eq!(
        remote,
        vec![
            Val::Obj(vec![
                ("table".into(), Val::Str("alpha".into())),
                (
                    "tail".into(),
                    Val::DeferredStr(vec![
                        StrPart::Lit(")".into()),
                        StrPart::Import("REMOTE".into()),
                    ]),
                ),
            ]),
            Val::Obj(vec![
                ("table".into(), Val::Str("beta".into())),
                ("tail".into(), Val::Str(")".into())),
            ]),
        ]
    );
}

#[test]
fn opaque_object_field_preserves_resolved_sibling_fields() {
    let mut vals = Vals::default();
    vals.insert(
        "TABLES".into(),
        vec![Val::Str("alpha".into()), Val::Str("beta".into())],
    );
    let consts = FxHashMap::default();
    let imports = FxHashSet::default();
    let result = eval_with(
        "const PLANS = TABLES.map((t) => ({ table: t, label: makeLabel(t) }));",
        &vals,
        &consts,
        &imports,
    )
    .unwrap();
    assert_eq!(result.len(), 2);
    for (row, expected) in result.iter().zip(["alpha", "beta"]) {
        let Val::Obj(fields) = row else {
            panic!("expected object row");
        };
        assert_eq!(fields[0], ("table".into(), Val::Str(expected.into())));
        assert!(
            matches!(&fields[1], (k, Val::Opaque(why)) if k == "label" && why.contains("it calls a function"))
        );
    }
}

#[test]
fn reading_opaque_field_in_later_projection_aborts_that_projection() {
    let mut vals = Vals::default();
    vals.insert(
        "PLANS".into(),
        vec![Val::Obj(vec![
            ("table".into(), Val::Str("alpha".into())),
            ("label".into(), Val::Opaque("it calls a function".into())),
        ])],
    );
    let consts = FxHashMap::default();
    let imports = FxHashSet::default();
    let err = eval_with(
        "const LABELS = PLANS.map((p) => `${p.label}`);",
        &vals,
        &consts,
        &imports,
    )
    .unwrap_err();
    assert!(err.contains("it calls a function"), "{err}");
    let ok = eval_with(
        "const TABLES = PLANS.map((p) => p.table);",
        &vals,
        &consts,
        &imports,
    )
    .unwrap();
    assert_eq!(ok, vec![Val::Str("alpha".into())]);
}

#[test]
fn shadowed_names_are_not_substituted_and_opaque_fields_mark_shared() {
    let mut vals = Vals::default();
    vals.insert(
        "ROWS".into(),
        vec![Val::Obj(vec![("table".into(), Val::Str("alpha".into()))])],
    );
    let mut consts = FxHashMap::default();
    consts.insert("alias".into(), "t".into());

    let allocator = Allocator::default();
    let src = "const OUT = ROWS.map((r) => `${alias}.${r.table}`);";
    let parsed = Parser::new(&allocator, src, SourceType::ts()).parse();
    let Statement::VariableDeclaration(v) = &parsed.program.body[0] else {
        panic!("expected const");
    };
    let init = v.declarations[0].init.as_ref().unwrap();
    let ctx = Ctx::new(&vals, src)
        .with_const_strings(&consts)
        .with_shadowed(&|name| name == "alias");
    assert!(expression_values(init, &ctx).is_err());

    let src2 = "const OUT = [...ROWS.map((r) => ({ table: r.table, ref: r ?? r }))];";
    let parsed2 = Parser::new(&allocator, src2, SourceType::ts()).parse();
    let Statement::VariableDeclaration(v2) = &parsed2.program.body[0] else {
        panic!("expected const");
    };
    let Expression::ArrayExpression(arr) = v2.declarations[0].init.as_ref().unwrap() else {
        panic!("expected array");
    };
    let ctx2 = Ctx::new(&vals, src2);
    let mut shares = Vec::new();
    let out = super::array_values_by_element(arr, &ctx2, &mut shares).unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(shares, vec![true]);
}
