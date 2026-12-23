use super::*;
use no_mistakes_ts_facts::extract::ValueCall;
use std::sync::Arc;
fn named(name: &str) -> ValueExpression {
    ValueExpression::Named {
        name: name.into(),
        scope: None,
        offset: 0,
        context: None,
    }
}

fn mutator_call(base: &str, method: &str) -> ValueCall {
    ValueCall {
        offset: 0,
        end: 1,
        source_callee: format!("{base}.{method}"),
        context: None,
        callee: ValueExpression::Member(Arc::new(named(base)), method.into()),
        arguments: Arc::new(vec![named("tables")]),
        last_argument_literal: false,
        bound: false,
        spread_at: None,
        once: false,
        repeated: false,
    }
}

#[test]
fn object_and_reflect_property_mutators_are_member_writes() {
    for (base, method) in [
        ("Object", "setPrototypeOf"),
        ("Reflect", "defineProperty"),
        ("Reflect", "deleteProperty"),
    ] {
        let flow = ValueFlowFacts {
            calls: vec![Arc::new(mutator_call(base, method))],
            ..Default::default()
        };
        assert!(
            WriteIndex::new(&flow).member_write("tables"),
            "{base}.{method}"
        );
    }
    let mut call = mutator_call("Object", "assign");
    call.callee = named("assign");
    call.source_callee = "assign".into();
    let flow = ValueFlowFacts {
        calls: vec![Arc::new(call)],
        ..Default::default()
    };
    assert!(!WriteIndex::new(&flow).member_write("tables"));
}
