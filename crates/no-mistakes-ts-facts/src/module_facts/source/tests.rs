use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

use super::super::{extract_program, TypeScriptModuleFacts};
use super::SourceFacts;

fn facts(source: &str) -> TypeScriptModuleFacts {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    extract_program(&parsed.program, false, true)
}

fn source_facts(module: &TypeScriptModuleFacts) -> &SourceFacts {
    module.source_facts.as_ref().unwrap()
}

#[test]
fn optional_chain_links_mark_calls_they_can_skip() {
    for (source, optional, may_be_skipped) in [
        ("run?.();", true, true),
        ("a?.b();", false, true),
        ("client?.send(value);", false, true),
        ("client.send?.(value);", true, true),
        ("a?.b.c(value);", false, true),
        ("a?.b!();", false, true),
        ("a?.b!.c();", false, true),
        ("(a?.b)();", false, false),
        ("client.send(value);", false, false),
    ] {
        let facts = facts(source);
        let calls = &source_facts(&facts).calls;
        assert_eq!(calls.len(), 1, "{source}");
        assert_eq!(
            (calls[0].optional, calls[0].may_be_skipped),
            (optional, may_be_skipped),
            "{source}"
        );
    }
}

#[test]
fn an_optional_chain_skips_later_calls_in_the_same_chain_only() {
    let module = facts("a?.b().c();");
    let calls = &source_facts(&module).calls;
    assert_eq!(calls.len(), 2);
    assert!(calls.iter().all(|call| call.may_be_skipped));

    let module = facts("run(a?.b);");
    let calls = &source_facts(&module).calls;
    assert_eq!(calls.len(), 1);
    assert_eq!((calls[0].optional, calls[0].may_be_skipped), (false, false));
}
