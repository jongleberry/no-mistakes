use super::failures::record_failure;
use super::*;

#[test]
fn shared_object_limit_reports_an_incomplete_check() {
    let file = Path::new("orders.ts");
    let class = Class {
        constructor_properties: FxHashMap::default(),
        params: FxHashMap::default(),
        fields: FxHashMap::default(),
        methods: FxHashMap::default(),
    };
    let object = Rc::new(Object {
        file,
        class: &class,
        properties: FxHashMap::default(),
        params: FxHashMap::default(),
    });
    let frame = Frame {
        file,
        bindings: FxHashMap::default(),
        object: None,
        call_line: None,
        depth: 0,
    };
    let mut effects = Effects {
        object_expansions: MAX_OBJECT_EXPANSIONS - 1,
        ..Effects::default()
    };

    let nested = frame
        .in_object(Rc::clone(&object), Some(12), &mut effects)
        .unwrap();
    assert!(nested.in_object(object, Some(12), &mut effects).is_none());
    let session = AnalysisSession::new(None);
    record_failure(
        &session,
        file,
        12,
        &effects.failure_reason(12, "exceeded the page-object nesting limit"),
    );
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].consumer, RULE_ID);
    assert_eq!(failures[0].file.as_deref(), Some(file));
    assert!(failures[0].message.contains("test on line 12"));
}
