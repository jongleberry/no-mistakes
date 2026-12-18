use super::mutated_names;
use oxc_allocator::Allocator;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use std::path::Path;

fn mutated(source: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = crate::ast::parse(
        Path::new("manifest.mts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let semantic = SemanticBuilder::new().build(&parsed.program).semantic;
    let mut names = mutated_names(&parsed.program, semantic.scoping())
        .into_iter()
        .collect::<Vec<_>>();
    names.sort();
    names
}

#[test]
fn nested_member_writes_mutate_their_module_array() {
    assert_eq!(
        mutated(
            "const SOURCES = [{ name: 'feed' }] as const;\n\
             SOURCES[0].name = 'archive';",
        ),
        ["SOURCES"]
    );
}

#[test]
fn nested_local_member_writes_do_not_mutate_a_module_array() {
    assert_eq!(
        mutated(
            "const SOURCES = [{ name: 'feed' }] as const;\n\
             function rename(row) { row.name = 'archive'; }",
        ),
        Vec::<String>::new()
    );
}

#[test]
fn handing_part_of_a_module_array_to_a_call_counts_as_mutation() {
    assert_eq!(
        mutated(
            "const SOURCES = [{ name: 'feed' }] as const;\n\
             rename(SOURCES[0]);",
        ),
        ["SOURCES"]
    );
}

#[test]
fn nested_array_mutating_calls_count_as_mutation() {
    assert_eq!(
        mutated(
            "const SOURCES = [{ ids: ['feed'] }] as const;\n\
             SOURCES[0].ids.push('archive');",
        ),
        ["SOURCES"]
    );
}

#[test]
fn nested_delete_counts_as_mutation() {
    assert_eq!(
        mutated(
            "const SOURCES = [{ name: 'feed' }] as const;\n\
             delete SOURCES[0].name;",
        ),
        ["SOURCES"]
    );
}
