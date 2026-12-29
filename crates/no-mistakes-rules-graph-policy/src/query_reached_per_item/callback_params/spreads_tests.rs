use super::{expanded_argument_at, ExpandedArg};
use no_mistakes_core::codebase::dependencies::extract::{ValueBinding, ValueCall, ValueExpression};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use std::sync::Arc;

#[test]
fn expanded_argument_edge_cases_cover_preceding_args_missing_facts_and_escapes() {
    let empty_ts = TsFileFacts::default();
    let call_without_facts = ValueCall {
        offset: 1,
        end: 10,
        source_callee: "run".into(),
        context: None,
        callee: ValueExpression::Unknown,
        arguments: Arc::new(vec![]),
        last_argument_literal: false,
        bound: false,
        spread_at: Some(0),
        once: false,
        repeated: false,
    };
    assert!(matches!(
        expanded_argument_at(&empty_ts, &call_without_facts, 0),
        ExpandedArg::UnknownSpread
    ));

    let mut ts = TsFileFacts::default();
    let first = ValueExpression::Named {
        name: "first".into(),
        scope: Some(1),
        offset: 2,
        context: None,
    };
    let second = ValueExpression::Named {
        name: "second".into(),
        scope: Some(1),
        offset: 3,
        context: None,
    };
    let tuple_ref = ValueExpression::Named {
        name: "tuple".into(),
        scope: Some(1),
        offset: 4,
        context: None,
    };
    let mut array_fields = no_mistakes_core::fx::FxHashMap::default();
    array_fields.insert("0".into(), second.clone());
    ts.value_flow.bindings.push(ValueBinding {
        immutable: true,
        owner: None,
        name: "tuple".into(),
        scope: 1,
        declared_at: 1,
        repeated: false,
        invalidated_at: None,
        mutation_contexts: Default::default(),
        value: ValueExpression::Unknown,
    });
    ts.value_flow
        .callbacks
        .bindings
        .entry(1)
        .or_default()
        .insert(
            "tuple".into(),
            ValueExpression::Array(Arc::new(array_fields)),
        );
    ts.value_flow
        .callbacks
        .spread_arguments
        .insert((1, 20, 1), true);
    ts.value_flow
        .callbacks
        .arguments
        .insert((1, 20, 1), tuple_ref.clone());
    let call = ValueCall {
        offset: 1,
        end: 20,
        source_callee: "run".into(),
        context: None,
        callee: ValueExpression::Unknown,
        arguments: Arc::new(vec![first.clone(), ValueExpression::Unknown, first.clone()]),
        last_argument_literal: false,
        bound: false,
        spread_at: Some(1),
        once: false,
        repeated: false,
    };
    assert!(matches!(expanded_argument_at(&ts, &call, 1), ExpandedArg::Element(v) if *v == second));

    // When a spread is empty, a trailing ordinary argument maps to its expanded slot.
    ts.value_flow.callbacks.arguments.insert(
        (1, 20, 1),
        ValueExpression::Array(Arc::new(Default::default())),
    );
    assert!(matches!(expanded_argument_at(&ts, &call, 1), ExpandedArg::Exact(v) if *v == first));

    // Escapes through Derived, Awaited, Either, OpenObject, or non-array tuple reject expansion.
    let mut escaped = ts.clone();
    escaped.value_flow.bindings.push(ValueBinding {
        immutable: true,
        owner: None,
        name: "holder".into(),
        scope: 1,
        declared_at: 5,
        repeated: false,
        invalidated_at: None,
        mutation_contexts: Default::default(),
        value: ValueExpression::OpenObject(
            Arc::new(Default::default()),
            Arc::from([ValueExpression::Awaited(Arc::new(ValueExpression::Either(
                Arc::new(ValueExpression::Undefined),
                Arc::new(ValueExpression::Derived(Arc::from([tuple_ref.clone()]))),
            )))]),
            Arc::from([]),
        ),
    });
    escaped
        .value_flow
        .callbacks
        .arguments
        .insert((1, 20, 1), tuple_ref.clone());
    assert!(matches!(
        expanded_argument_at(&escaped, &call, 1),
        ExpandedArg::UnknownSpread
    ));

    let mut non_array = ts;
    non_array.value_flow.callbacks.bindings.clear();
    non_array
        .value_flow
        .callbacks
        .arguments
        .insert((1, 20, 1), tuple_ref);
    assert!(matches!(
        expanded_argument_at(&non_array, &call, 1),
        ExpandedArg::UnknownSpread
    ));
}
