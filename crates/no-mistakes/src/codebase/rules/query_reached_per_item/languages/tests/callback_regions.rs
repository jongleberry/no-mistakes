use super::super::regions::scan;
use super::bindings::fixture;

#[test]
fn elixir_comprehension_and_reducer_calls_are_repeated() {
    let parsed = scan(&fixture("callbacks.ex"), "ex");
    assert!(!parsed.unparseable);
    let store_calls: Vec<_> = parsed
        .loops
        .iter()
        .filter(|call| call.callee == "example.store.read_row")
        .map(|call| (call.line, call.construct))
        .collect();
    assert_eq!(store_calls, [(3, "for"), (5, "each")]);
}

#[test]
fn python_keyword_callbacks_distinguish_opaque_dispatch_and_sorted_key() {
    let parsed = scan(&fixture("callbacks.py"), "py");
    assert!(!parsed.unparseable);
    let repeated: Vec<_> = parsed
        .loops
        .iter()
        .map(|call| (call.line, call.callee.as_str()))
        .collect();
    assert_eq!(repeated, [(5, "<callback>"), (6, "store.read_row")]);
}
