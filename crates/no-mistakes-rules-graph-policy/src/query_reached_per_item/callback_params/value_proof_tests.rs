use super::{has_callable_mutation, object_is_thenable};
use no_mistakes_core::codebase::dependencies::extract::{
    CallableId, ShortCircuitOperator, ValueCall, ValueExpression,
};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::fx::FxHashMap;
use std::sync::Arc;

#[test]
fn thenable_object_and_mutation_helpers_distinguish_safe_objects() {
    let mut clean_props = FxHashMap::default();
    clean_props.insert("then".to_string(), ValueExpression::Null);
    clean_props.insert("ok".to_string(), ValueExpression::Scalar(true));
    assert!(!object_is_thenable(&ValueExpression::Object(
        Arc::new(clean_props),
        false
    )));

    let mut proto_props = FxHashMap::default();
    proto_props.insert("__proto__".to_string(), ValueExpression::Unknown);
    assert!(object_is_thenable(&ValueExpression::Object(
        Arc::new(proto_props),
        false
    )));

    let mut callable_then_props = FxHashMap::default();
    callable_then_props.insert("then".to_string(), ValueExpression::Callable(CallableId(1)));
    assert!(object_is_thenable(&ValueExpression::Object(
        Arc::new(callable_then_props),
        false
    )));

    assert!(object_is_thenable(&ValueExpression::OpenObject(
        Arc::default(),
        Vec::new().into(),
        Vec::new().into()
    )));
    assert!(!object_is_thenable(&ValueExpression::Array(Arc::default())));
    assert!(object_is_thenable(&ValueExpression::Unknown));

    let mut ts = TsFileFacts::default();
    ts.value_flow.calls.push(std::sync::Arc::new(ValueCall {
        context: None,
        offset: 0,
        end: 10,
        source_callee: "Reflect.set".to_string(),
        callee: ValueExpression::Member(
            Arc::new(ValueExpression::Named {
                name: "Reflect".to_string(),
                scope: None,
                offset: 0,
                context: None,
            }),
            "set".to_string(),
        ),
        arguments: Arc::new(vec![ValueExpression::Named {
            name: "obj".to_string(),
            scope: Some(0),
            offset: 1,
            context: None,
        }]),
        last_argument_literal: false,
        bound: false,
        spread_at: None,
        repeated: false,
        once: false,
    }));
    assert!(has_callable_mutation(&ts, "obj", 0));
    assert!(!has_callable_mutation(&ts, "other", 0));
    let _ = ShortCircuitOperator::And;
}
