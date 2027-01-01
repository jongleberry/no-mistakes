use super::super::super::config::Sinks;
use super::super::super::CheckFactMap;
use super::super::resolve::ResolveContext;
use super::super::value_proof::CallbackValue;
use super::super::{ArgOutcome, CallbackSinks, PerItemParamIndex};
use super::{
    eval_receiver_value, resolve_member_filtered, resolve_member_on_expr, union_opt, ReceiverFilter,
};
use no_mistakes_core::codebase::dependencies::extract::{
    CallableId, ImportedBinding, ImportedBindingKind, ShortCircuitOperator, ValueBinding,
    ValueExpression,
};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::config::v2::{schema::EffectKindConfig, NoMistakesConfig};
use no_mistakes_core::fx::FxHashMap;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn eval_receiver_and_member_paths_cover_branches_and_bounds() {
    let root = PathBuf::from("proj");
    let entry = root.join("src/a.mts");
    let mut a_ts = TsFileFacts::default();
    a_ts.value_flow.bindings.push(ValueBinding {
        immutable: true,
        owner: None,
        name: "inv".to_string(),
        scope: 1,
        declared_at: 0,
        repeated: false,
        invalidated_at: None,
        mutation_contexts: Default::default(),
        value: ValueExpression::Unknown,
    });
    a_ts.value_flow
        .callbacks
        .invocation_bindings
        .entry(1)
        .or_default()
        .insert("inv".to_string(), ValueExpression::Scalar(true));
    a_ts.value_flow.bindings.push(ValueBinding {
        immutable: true,
        owner: None,
        name: "bnd".to_string(),
        scope: 1,
        declared_at: 0,
        repeated: false,
        invalidated_at: None,
        mutation_contexts: Default::default(),
        value: ValueExpression::Derived(Arc::from([])),
    });
    a_ts.value_flow
        .callbacks
        .bindings
        .entry(1)
        .or_default()
        .insert("bnd".to_string(), ValueExpression::Null);
    a_ts.imported_bindings.push(ImportedBinding {
        specifier: "ext-pkg".to_string(),
        imported: "*".to_string(),
        local: "ns".to_string(),
        kind: ImportedBindingKind::Namespace,
        is_type_only: false,
    });

    let mut facts = CheckFactMap::default();
    facts
        .ts
        .insert(entry.clone(), crate::tests::file_facts(a_ts.clone()));
    let graph = no_mistakes_core::codebase::dependencies::graph::from_raw_maps(
        root.clone(),
        HashMap::new(),
        HashMap::new(),
    );
    let config = NoMistakesConfig::default();
    let effect = EffectKindConfig::default();
    let sinks_inner = Sinks::new(&effect, &graph);
    let known_imports = FxHashMap::default();
    let sinks = CallbackSinks {
        current: &sinks_inner,
        known_imports: &known_imports,
    };
    let calls = PerItemParamIndex::build(&root, &config, &graph, &facts, None);
    let mutated = BTreeSet::new();
    let ctx = ResolveContext {
        graph: &graph,
        facts: &facts,
        calls: &calls,
        entry: &entry,
        ts: &a_ts,
        file: &entry,
        sinks,
        effect: &effect,
        excluded: &[],
        mutated_exported_objects: &mutated,
        depth: 0,
        await_result: false,
    };

    assert_eq!(
        eval_receiver_value(&ResolveContext { depth: 4, ..ctx }, &ValueExpression::Null),
        CallbackValue::UNKNOWN
    );
    assert_eq!(
        eval_receiver_value(&ctx, &ValueExpression::Callable(CallableId(1))),
        CallbackValue::FRESH_FUNCTION
    );
    assert_eq!(
        eval_receiver_value(&ctx, &ValueExpression::Scalar(false)),
        CallbackValue::scalar(false)
    );
    assert_eq!(
        eval_receiver_value(
            &ctx,
            &ValueExpression::Named {
                name: "ns".into(),
                scope: Some(0),
                offset: 0,
                context: None
            }
        ),
        CallbackValue::OBJECT
    );
    assert_eq!(
        eval_receiver_value(
            &ctx,
            &ValueExpression::Named {
                name: "inv".into(),
                scope: Some(1),
                offset: 0,
                context: None
            }
        ),
        CallbackValue::scalar(true)
    );
    assert_eq!(
        eval_receiver_value(
            &ctx,
            &ValueExpression::Named {
                name: "bnd".into(),
                scope: Some(1),
                offset: 0,
                context: None
            }
        ),
        CallbackValue::NULLISH
    );
    assert_eq!(
        eval_receiver_value(
            &ctx,
            &ValueExpression::Nullish(
                Arc::new(ValueExpression::Scalar(true)),
                Arc::new(ValueExpression::Null)
            )
        ),
        CallbackValue::scalar(true)
    );
    assert_eq!(
        eval_receiver_value(
            &ctx,
            &ValueExpression::ShortCircuit(
                ShortCircuitOperator::Or,
                Arc::new(ValueExpression::Scalar(true)),
                Arc::new(ValueExpression::Null)
            )
        ),
        CallbackValue::scalar(true)
    );
    assert_eq!(
        eval_receiver_value(
            &ctx,
            &ValueExpression::ShortCircuit(
                ShortCircuitOperator::And,
                Arc::new(ValueExpression::Scalar(false)),
                Arc::new(ValueExpression::Null)
            )
        ),
        CallbackValue::scalar(false)
    );
    assert_eq!(
        eval_receiver_value(
            &ctx,
            &ValueExpression::Awaited(Arc::new(ValueExpression::Object(Arc::default(), false)))
        ),
        CallbackValue::NON_THENABLE_OBJECT
    );

    let mut out = ArgOutcome::default();
    let obj = ValueExpression::Object(
        Arc::new(FxHashMap::from_iter([("x".into(), ValueExpression::Null)])),
        false,
    );
    assert_eq!(
        resolve_member_on_expr(&ctx, &ValueExpression::Null, &[], &mut out),
        CallbackValue::NULLISH
    );
    assert_eq!(
        resolve_member_on_expr(&ctx, &obj, &["missing"], &mut out),
        CallbackValue::UNKNOWN
    );
    let nested = ValueExpression::Object(
        Arc::new(FxHashMap::from_iter([("inner".into(), obj.clone())])),
        false,
    );
    assert_eq!(
        resolve_member_on_expr(&ctx, &nested, &["inner", "x"], &mut out),
        CallbackValue::NULLISH
    );
    let member_expr = ValueExpression::Member(Arc::new(nested.clone()), "inner".into());
    assert_eq!(
        resolve_member_on_expr(&ctx, &member_expr, &["x"], &mut out),
        CallbackValue::NULLISH
    );
    assert_eq!(
        resolve_member_on_expr(
            &ctx,
            &ValueExpression::Awaited(Arc::new(nested)),
            &["inner", "x"],
            &mut out
        ),
        CallbackValue::NULLISH
    );
    assert_eq!(
        resolve_member_on_expr(
            &ctx,
            &ValueExpression::Nullish(Arc::new(obj.clone()), Arc::new(ValueExpression::Null)),
            &["x"],
            &mut out
        ),
        CallbackValue::NULLISH
    );
    assert_eq!(
        resolve_member_on_expr(
            &ctx,
            &ValueExpression::ShortCircuit(
                ShortCircuitOperator::Or,
                Arc::new(obj.clone()),
                Arc::new(ValueExpression::Null)
            ),
            &["x"],
            &mut out
        ),
        CallbackValue::NULLISH
    );
    let and_truthy = ValueExpression::ShortCircuit(
        ShortCircuitOperator::And,
        Arc::new(ValueExpression::Scalar(true)),
        Arc::new(obj),
    );
    assert_eq!(
        resolve_member_on_expr(&ctx, &and_truthy, &["x"], &mut out),
        CallbackValue::NULLISH
    );
    let and_falsy = ValueExpression::ShortCircuit(
        ShortCircuitOperator::And,
        Arc::new(ValueExpression::Scalar(false)),
        Arc::new(ValueExpression::Null),
    );
    assert_eq!(
        resolve_member_on_expr(&ctx, &and_falsy, &["x"], &mut out),
        CallbackValue::scalar(false)
    );

    let clean_obj = ValueExpression::Object(
        Arc::new(FxHashMap::from_iter([(
            "x".into(),
            ValueExpression::Scalar(true),
        )])),
        false,
    );
    assert_eq!(union_opt(None, None), None);
    assert_eq!(
        union_opt(Some(CallbackValue::NULLISH), None),
        Some(CallbackValue::NULLISH)
    );
    assert_eq!(
        union_opt(None, Some(CallbackValue::NULLISH)),
        Some(CallbackValue::NULLISH)
    );
    assert_eq!(
        union_opt(
            Some(CallbackValue::NULLISH),
            Some(CallbackValue::scalar(true))
        ),
        Some(CallbackValue::NULLISH.union(CallbackValue::scalar(true)))
    );
    assert_eq!(
        resolve_member_filtered(
            &ctx,
            &ValueExpression::Undefined,
            &["x"],
            ReceiverFilter::NonNullish,
            &mut out
        ),
        None
    );
    assert_eq!(
        resolve_member_filtered(
            &ctx,
            &ValueExpression::Scalar(false),
            &["x"],
            ReceiverFilter::Truthy,
            &mut out
        ),
        None
    );
    assert_eq!(
        resolve_member_filtered(
            &ctx,
            &ValueExpression::Named {
                name: "bnd".into(),
                scope: Some(1),
                offset: 0,
                context: None
            },
            &["x"],
            ReceiverFilter::NonNullish,
            &mut out
        ),
        None
    );
    for (expr, filter) in [
        (
            ValueExpression::Nullish(Arc::new(ValueExpression::Null), Arc::new(clean_obj.clone())),
            ReceiverFilter::NonNullish,
        ),
        (
            ValueExpression::Nullish(Arc::new(clean_obj.clone()), Arc::new(ValueExpression::Null)),
            ReceiverFilter::NonNullish,
        ),
        (
            ValueExpression::ShortCircuit(
                ShortCircuitOperator::Or,
                Arc::new(ValueExpression::Scalar(false)),
                Arc::new(clean_obj.clone()),
            ),
            ReceiverFilter::Truthy,
        ),
        (
            ValueExpression::ShortCircuit(
                ShortCircuitOperator::Or,
                Arc::new(clean_obj.clone()),
                Arc::new(ValueExpression::Null),
            ),
            ReceiverFilter::Truthy,
        ),
        (
            ValueExpression::Either(Arc::new(ValueExpression::Null), Arc::new(clean_obj)),
            ReceiverFilter::NonNullish,
        ),
    ] {
        assert_eq!(
            resolve_member_filtered(&ctx, &expr, &["x"], filter, &mut out),
            Some(CallbackValue::scalar(true))
        );
    }
    let mut param_out = ArgOutcome::default();
    let await_ctx = ResolveContext {
        await_result: true,
        ..ctx
    };
    let param_expr = ValueExpression::Named {
        name: "param".into(),
        scope: Some(1),
        offset: 0,
        context: None,
    };
    assert_eq!(
        resolve_member_filtered(
            &await_ctx,
            &param_expr,
            &["x"],
            ReceiverFilter::NonNullish,
            &mut param_out
        ),
        Some(CallbackValue::UNKNOWN)
    );
    assert!(param_out.unresolved);
}
