use super::extract;
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::path::Path;

fn mutated(source: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = no_mistakes_core::ast::parse(
        Path::new("manifest.mts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let mut names = extract(&parsed.program)
        .mutated
        .into_iter()
        .collect::<Vec<_>>();
    names.sort();
    names
}

#[test]
fn shared_writes_propagate_through_already_disqualified_copies() {
    // The slot write disqualifies `copy` without sharing its rows, but row one
    // is still the same object as SOURCES row one. The deep write through
    // `derived` therefore changes SOURCES even though propagation reaches
    // `copy` first and `copy` is already marked.
    let source = r#"
        const SOURCES = [{ name: 'feed' }, { name: 'other' }];
        const copy = [...SOURCES];
        copy[0] = { name: 'archive' };
        const derived = [...copy];
        derived[1].name = 'changed';
    "#;
    let names = mutated(source);
    assert!(
        names.contains(&"SOURCES".to_string()),
        "SOURCES should be mutated: {names:?}"
    );
}

#[test]
fn shared_writes_follow_copies_to_every_spread_source() {
    let source = r#"
        const FEEDS = [{ name: 'feed' }];
        const ARCHIVES = [{ name: 'archive' }];
        const copy = [...FEEDS, ...ARCHIVES];
        copy[0].name = 'changed';
    "#;
    let names = mutated(source);
    for expected in ["FEEDS", "ARCHIVES"] {
        assert!(
            names.contains(&expected.to_string()),
            "{expected} should be mutated: {names:?}"
        );
    }
}
