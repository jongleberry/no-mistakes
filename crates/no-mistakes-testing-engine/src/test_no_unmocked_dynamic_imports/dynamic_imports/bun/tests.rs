use super::Bun;
use std::path::Path;

fn saved_facts(file: &str) -> Bun {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-unmocked-dynamic-imports/fixture")
        .join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    no_mistakes_ts_facts::ast::with_program(&path, &source, |program, source| {
        let built = oxc_semantic::SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program);
        assert!(built.diagnostics.is_empty());
        super::collect(source, &built.semantic)
    })
    .unwrap()
}

#[test]
fn a_single_wrapper_keeps_one_loader_and_one_caller_without_spare_slots() {
    let facts = saved_facts("bun-cross-method/src/wrapper.ts");
    assert!(!facts.imported);
    let calls = &facts.loader_calls["./lazy"];
    assert_eq!(calls.len(), 1);
    assert_eq!(calls.capacity(), 1);
    assert_eq!(calls[0].name, "load");
    let callers = &calls[0].callers;
    assert_eq!(callers.len(), 1);
    assert_eq!(callers.capacity(), 1);
    assert_eq!(callers[0].binding.as_deref(), Some("wrapper"));
    assert_eq!(callers[0].member.as_deref(), Some("run"));
}

#[test]
fn a_module_initializer_needs_no_caller_allocation() {
    let facts = saved_facts("bun-cross-method/src/eager.ts");
    let call = &facts.loader_calls["./wrapper"][0];
    assert!(call.initializer);
    assert_eq!(call.member.as_deref(), Some("run"));
    assert_eq!(call.callers.capacity(), 0);
}

#[test]
fn repeated_references_keep_both_loader_calls() {
    let facts = saved_facts("bun-unread/loader.test.ts");
    let calls = &facts.loader_calls["./lazy"];
    assert_eq!(calls.len(), 2);
    assert!(calls.iter().all(|call| call.name == "load"));
    assert!(calls.iter().all(|call| call.positions.len() == 1));
    assert_ne!(calls[0].positions, calls[1].positions);
}
