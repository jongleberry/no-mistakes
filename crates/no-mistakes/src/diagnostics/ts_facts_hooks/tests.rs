use super::ensure_registered;
use crate::diagnostics::{with_observer, InvocationObserver};
use no_mistakes_ts_facts::hooks::{record_work, trace_current_file, trace_file, FilePass};
use std::path::Path;

#[test]
fn ts_facts_hooks_handle_disabled_and_active_observers() {
    ensure_registered();
    with_observer(None, || {
        record_work("facts.call_arguments.collections", 1);
        assert_eq!(trace_file(FilePass::Parse, Path::new("a.ts"), 4, || 2), 2);
        assert_eq!(trace_current_file(FilePass::ValueFlowExtract, 4, || 3), 3);
    });
    let observer = InvocationObserver::new(true);
    with_observer(Some(observer.clone()), || {
        record_work("facts.call_arguments.collections", 2);
        assert_eq!(trace_file(FilePass::Parse, Path::new("b.ts"), 8, || 5), 5);
        assert_eq!(trace_current_file(FilePass::ValueFlowFinalize, 8, || 7), 7);
    });
    assert_eq!(
        observer.snapshot().work["facts.call_arguments.collections"],
        2
    );

    let root = std::path::PathBuf::from("/virtual/ts-facts-hooks-non-parse");
    let file = root.join("value-flow.ts");
    crate::ast::begin_parse_count_this_thread(&root);
    assert_eq!(trace_file(FilePass::ValueFlowExtract, &file, 4, || 9), 9);
    assert_eq!(trace_file(FilePass::Parse, &file, 4, || 11), 11);
    let counts = crate::ast::finish_parse_count(&root);
    assert_eq!(counts.get(&file), Some(&1));
}
