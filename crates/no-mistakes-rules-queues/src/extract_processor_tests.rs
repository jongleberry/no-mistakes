use super::record_dispatch_scope;
use std::collections::HashSet;

#[test]
fn a_job_note_outside_a_function_does_not_open_a_dispatch_scope() {
    let mut scopes = HashSet::new();
    record_dispatch_scope(&mut scopes, &[]);
    assert!(scopes.is_empty());
    record_dispatch_scope(&mut scopes, &[12, 40]);
    assert_eq!(scopes, HashSet::from([40]));
}
