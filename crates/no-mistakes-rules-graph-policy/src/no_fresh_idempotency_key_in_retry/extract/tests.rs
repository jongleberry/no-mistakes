use super::super::facts::{FileFacts, FnFacts, FnId};
use super::collect;
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::path::PathBuf;

fn parse_fixture(rel: &str) -> FileFacts {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    let source = std::fs::read_to_string(&path).expect("fixture should be readable");
    let allocator = Allocator::default();
    let parsed = no_mistakes_ts_facts::ast::parse(&path, &allocator, &source, SourceType::ts());
    assert!(
        parsed.diagnostics.is_empty(),
        "fixture {} failed to parse: {:?}",
        path.display(),
        parsed.diagnostics
    );
    collect(&source, &parsed.program, None)
}

fn find_fn<'a>(facts: &'a FileFacts, name: &str) -> (FnId, &'a FnFacts) {
    facts
        .functions
        .iter()
        .enumerate()
        .find(|(_, func)| func.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("function `{name}` not found in fixture"))
}

#[test]
fn arguments_flags_follow_enclosing_non_arrow_function() {
    let facts = parse_fixture(
        "../../test-cases/rules/no-fresh-idempotency-key-in-retry/key-values/rest-params.ts",
    );

    for name in ["restCall", "posRestCall", "immediateNonArrowArgs"] {
        let (_, func) = find_fn(&facts, name);
        assert!(
            !func.reads_arguments,
            "{name} should not mark reads_arguments"
        );
    }

    for name in [
        "argsCall",
        "arrowMutatesArgs",
        "immediateArrowArgs",
        "arrowReadsArgs",
    ] {
        let (_, func) = find_fn(&facts, name);
        assert!(func.reads_arguments, "{name} should mark reads_arguments");
    }

    let (mutates_id, mutates_fn) = find_fn(&facts, "arrowMutatesArgs");
    assert!(
        mutates_fn.mutated_arguments,
        "arrowMutatesArgs should record mutated_arguments from its nested arrow"
    );
    let reset_arrow = facts
        .functions
        .iter()
        .find(|func| func.parent == Some(mutates_id) && func.is_arrow)
        .expect("reset arrow inside arrowMutatesArgs should exist");
    assert!(
        !reset_arrow.mutated_arguments,
        "nested arrow reset should not hold mutated_arguments"
    );
    assert!(
        !reset_arrow.reads_arguments,
        "nested arrow reset should not hold reads_arguments"
    );

    for name in ["arrowReadsArgs", "immediateArrowArgs"] {
        let (parent_id, _) = find_fn(&facts, name);
        let arrow = facts
            .functions
            .iter()
            .find(|func| func.parent == Some(parent_id) && func.is_arrow)
            .unwrap_or_else(|| panic!("nested arrow inside {name} should exist"));
        assert!(
            !arrow.reads_arguments,
            "nested arrow inside {name} should not hold reads_arguments"
        );
    }
}
