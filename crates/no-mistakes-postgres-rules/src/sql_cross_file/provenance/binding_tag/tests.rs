use super::super::bindings::Bindings;
use super::is_bind_tag;
use crate::sql_cross_file::fixtures::TsFileFacts;
use crate::sql_cross_file::fixtures::{CheckFactMap, CheckFileFacts};
use no_mistakes_ts_facts::extract::{
    ImportedBinding, ImportedBindingKind, ValueBinding, ValueCall, ValueExpression, ValueFlowFacts,
};
use std::path::PathBuf;
use std::sync::Arc;

fn tag(arguments: Vec<ValueExpression>, callee: ValueExpression) -> std::sync::Arc<ValueCall> {
    std::sync::Arc::new(ValueCall {
        offset: 10,
        end: 90,
        source_callee: "sql".to_string(),
        context: None,
        callee,
        arguments: Arc::new(arguments),
        last_argument_literal: false,
        bound: false,
        spread_at: None,
        once: false,
        repeated: false,
    })
}

fn import(specifier: &str, kind: ImportedBindingKind, imported: &str) -> ImportedBinding {
    ImportedBinding {
        specifier: specifier.to_string(),
        local: "sql".to_string(),
        imported: imported.to_string(),
        kind,
        is_type_only: false,
    }
}

fn named() -> ValueExpression {
    ValueExpression::Named {
        name: "sql".to_string(),
        scope: None,
        offset: 10,
        context: None,
    }
}

fn scoped() -> ValueExpression {
    ValueExpression::Named {
        name: "sql".to_string(),
        scope: Some(1),
        offset: 10,
        context: None,
    }
}

fn local() -> ValueBinding {
    ValueBinding {
        immutable: true,
        owner: None,
        name: "sql".to_string(),
        scope: 1,
        declared_at: 0,
        repeated: false,
        invalidated_at: None,
        mutation_contexts: Default::default(),
        value: ValueExpression::Unknown,
    }
}

fn verdict(call: &ValueCall, imports: Vec<ImportedBinding>, bindings: Vec<ValueBinding>) -> bool {
    let file = PathBuf::from("query.ts");
    let ts = TsFileFacts {
        value_flow: ValueFlowFacts {
            bindings,
            ..ValueFlowFacts::default()
        },
        imported_bindings: imports,
        ..TsFileFacts::default()
    };
    let mut facts = CheckFactMap::default();
    facts.files.push(file.clone());
    facts.ts.insert(
        file.clone(),
        Arc::new(CheckFileFacts {
            ts: Arc::new(ts),
            ..CheckFileFacts::default()
        }),
    );
    is_bind_tag(&Bindings::new(&facts), &file, call)
}

const MODULE: &str = "sql-template-strings";

#[test]
fn only_sql_template_strings_tags_bind() {
    let call = tag(vec![ValueExpression::Unknown], named());
    for (imports, expected) in [
        (
            vec![import(MODULE, ImportedBindingKind::Default, "default")],
            true,
        ),
        (
            vec![import(MODULE, ImportedBindingKind::Named, "SQL")],
            true,
        ),
        (
            vec![import(MODULE, ImportedBindingKind::Named, "other")],
            false,
        ),
        (
            vec![import(MODULE, ImportedBindingKind::Namespace, "*")],
            false,
        ),
        (
            vec![import("other", ImportedBindingKind::Default, "default")],
            false,
        ),
        (vec![], false),
    ] {
        assert_eq!(verdict(&call, imports, vec![]), expected);
    }
}

#[test]
fn plain_calls_and_shadowed_tags_do_not_bind() {
    let default = || vec![import(MODULE, ImportedBindingKind::Default, "default")];
    let plain = tag(
        vec![ValueExpression::Awaited(Arc::new(ValueExpression::Unknown))],
        named(),
    );
    assert!(!verdict(&plain, default(), vec![]));
    let empty = tag(vec![], named());
    assert!(!verdict(&empty, default(), vec![]));
    let template = tag(vec![ValueExpression::Unknown], scoped());
    assert!(!verdict(&template, default(), vec![local()]));
    assert!(!verdict(&template, default(), vec![]));
    assert!(verdict(
        &tag(vec![ValueExpression::Unknown], named()),
        default(),
        vec![local()]
    ));
}

#[test]
fn bind_spans_and_leading_tag_follow_the_tag_call() {
    use super::{bind_spans, leads_with_bind_tag};
    let call = tag(vec![ValueExpression::Unknown], named());
    let chained = ValueCall {
        offset: 0,
        end: 100,
        callee: ValueExpression::Member(
            Arc::new(ValueExpression::Call(call.offset, call.end)),
            "append".to_string(),
        ),
        ..tag(vec![], named()).as_ref().clone()
    };
    let calls = vec![call, Arc::new(chained)];
    let path = PathBuf::from("query.ts");
    let ts = TsFileFacts {
        imported_bindings: vec![import(MODULE, ImportedBindingKind::Default, "default")],
        ..TsFileFacts::default()
    };
    let mut facts = CheckFactMap::default();
    facts.files.push(path.clone());
    facts.ts.insert(
        path.clone(),
        Arc::new(CheckFileFacts {
            ts: Arc::new(ts),
            ..CheckFileFacts::default()
        }),
    );
    let bindings = Bindings::new(&facts);
    assert_eq!(bind_spans(&bindings, &path, &calls), vec![(10, 90)]);
    assert!(leads_with_bind_tag(
        &bindings,
        &path,
        &calls,
        &ValueExpression::Call(10, 90)
    ));
    assert!(leads_with_bind_tag(
        &bindings,
        &path,
        &calls,
        &ValueExpression::Call(0, 100)
    ));
    assert!(!leads_with_bind_tag(
        &bindings,
        &path,
        &calls,
        &ValueExpression::Call(1, 2)
    ));
    assert!(!leads_with_bind_tag(
        &bindings,
        &path,
        &calls,
        &ValueExpression::Unknown
    ));
}

#[test]
fn plain_literal_calls_share_the_tag_shape_without_interpolations() {
    let path =
        crate::sql_cross_file::fixtures::rule_fixture_root("postgres-no-unbounded-sql-identifier")
            .join("pass-sql-template-plain-call/src/query.ts");
    let facts = crate::sql_cross_file::fixtures::collect_ts_facts(std::slice::from_ref(&path))
        .remove(&path)
        .unwrap();
    let call = facts
        .value_flow
        .calls
        .iter()
        .find(|call| call.source_callee == "sql")
        .unwrap();
    assert_eq!(call.arguments.as_slice(), &[ValueExpression::Unknown]);
    assert!(call.last_argument_literal);
    assert!(verdict(
        call,
        facts.imported_bindings.clone(),
        facts.value_flow.bindings.clone()
    ));
}

#[test]
fn cross_file_member_tags_share_the_write_proof() {
    use crate::sql_cross_file::fixtures::collect_ts_facts;
    use crate::sql_fragment_escape::tags::{is_fragment_binding, TagFacts};
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded/member-cross-file.ts");
    let ts = Arc::new(
        collect_ts_facts(std::slice::from_ref(&path))
            .remove(&path)
            .unwrap(),
    );
    let mut facts = CheckFactMap::default();
    facts.files.push(path.clone());
    facts.ts.insert(
        path.clone(),
        Arc::new(CheckFileFacts {
            ts: ts.clone(),
            ..Default::default()
        }),
    );
    let bindings = Bindings::new(&facts);
    let view = TagFacts {
        imported_bindings: &ts.imported_bindings,
        value_flow: &ts.value_flow,
    };
    for (name, member) in [
        ("direct", "unsafe"),
        ("parent", "tools.sql"),
        ("viaAlias", "nested.raw"),
        ("computed", "dynamic.sql"),
        ("stable", "nested.stable"),
    ] {
        let tags = [no_mistakes_postgres_engine::TrustedSqlTag {
            module: "@example/db".into(),
            name: format!("sql.{member}"),
        }];
        let binding = ts
            .value_flow
            .bindings
            .iter()
            .find(|b| b.name == name)
            .unwrap();
        let call = ts
            .value_flow
            .calls
            .iter()
            .find(|c| c.source_callee == format!("tag.{member}"))
            .unwrap();
        assert_eq!(
            super::is_parameterized_tag(&bindings, &path, call, &tags),
            name == "stable",
            "{name}"
        );
        assert_eq!(
            is_fragment_binding(view, &tags, binding),
            name == "stable",
            "{name}"
        );
    }
}
