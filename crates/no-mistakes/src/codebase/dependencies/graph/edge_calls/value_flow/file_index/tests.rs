use super::{Arc, FlowFileIndex, SiteKeys, ValueCall};
use crate::codebase::dependencies::extract::{ValueExpression, ValueFlowFacts};

fn call(callee: &str, end: u32) -> Arc<ValueCall> {
    Arc::new(ValueCall {
        offset: 7,
        end,
        source_callee: callee.to_owned(),
        context: None,
        callee: ValueExpression::Unknown,
        arguments: Arc::default(),
        last_argument_literal: false,
        bound: false,
        spread_at: None,
        once: false,
        repeated: false,
    })
}

#[test]
fn single_callee_shares_the_last_call_at_an_offset() {
    let last = call("load", 20);
    let flow = ValueFlowFacts {
        calls: vec![call("load", 15), Arc::clone(&last)],
        ..Default::default()
    };
    let index = FlowFileIndex::new(&flow, &[], &[]);
    let keys = &index.sites[&7];
    assert!(matches!(keys, SiteKeys::Single(record, _) if Arc::ptr_eq(record, &last)));
    assert_eq!(keys.get("load"), Some(&(7, 20)));
    assert_eq!(keys.get("other"), None);
}

#[test]
fn shared_offset_preserves_the_last_span_for_each_callee() {
    let flow = ValueFlowFacts {
        calls: vec![call("load", 12), call("load().run", 18), call("load", 22)],
        ..Default::default()
    };
    let index = FlowFileIndex::new(&flow, &[], &[]);
    let keys = &index.sites[&7];
    assert_eq!(keys.get("load"), Some(&(7, 22)));
    assert_eq!(keys.get("load().run"), Some(&(7, 18)));
    assert_eq!(keys.get("run"), None);
}
