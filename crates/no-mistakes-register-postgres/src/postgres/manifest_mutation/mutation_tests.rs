use super::{scan, Mutations};
use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_span::SourceType;
use std::collections::HashSet;
use std::path::Path;

fn mutated_names(program: &Program<'_>, scoping: &Scoping) -> Mutations {
    scan(program, scoping, false, true, HashSet::new())
}

pub(super) fn mutated(source: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = no_mistakes_core::ast::parse(
        Path::new("manifest.mts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let semantic = SemanticBuilder::new().build(&parsed.program).semantic;
    let mut names = mutated_names(&parsed.program, semantic.scoping())
        .mutated
        .into_iter()
        .collect::<Vec<_>>();
    names.sort();
    names
}

pub(super) fn shared(source: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = no_mistakes_core::ast::parse(
        Path::new("manifest.mts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let semantic = SemanticBuilder::new().build(&parsed.program).semantic;
    let mut names = mutated_names(&parsed.program, semantic.scoping())
        .shared
        .into_iter()
        .collect::<Vec<_>>();
    names.sort();
    names
}

#[test]
fn copy_slot_writes_do_not_share_rows() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        const copy = [...SOURCES];
        copy[0] = { name: 'archive' };
        copy.push({ name: 'other' });
    "#;
    assert_eq!(mutated(source), ["copy"]);
    assert!(shared(source).is_empty());
}

#[test]
fn writes_through_copy_rows_are_shared() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        const copy = SOURCES.filter((row) => row.name);
        copy[0]!.name = 'archive';
    "#;
    assert_eq!(mutated(source), ["copy"]);
    assert_eq!(shared(source), ["copy"]);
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
fn direct_writes_and_array_calls_mutate_without_sharing_rows() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        let copy = [...SOURCES];
        copy = [];
        copy.push({ name: 'archive' });
    "#;
    assert_eq!(mutated(source), ["copy"]);
    assert!(shared(source).is_empty());
}

#[test]
fn nested_updates_count_as_mutation() {
    let source = r#"
        const SOURCES = [{ count: 0 }];
        SOURCES[0].count++;
    "#;
    assert_eq!(mutated(source), ["SOURCES"]);
    assert_eq!(shared(source), ["SOURCES"]);
}

#[test]
fn copy_slot_deletes_do_not_share_rows() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        const copy = [...SOURCES];
        delete copy[0];
    "#;
    assert_eq!(mutated(source), ["copy"]);
    assert!(shared(source).is_empty());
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

#[test]
fn wrapped_computed_and_static_member_callees_count_as_mutation() {
    for call in [
        r#"(LEAF["pop"] as () => string)();"#,
        r#"(LEAF.pop as () => string)();"#,
        r#"(LEAF.push!)("x");"#,
        r#"((LEAF.shift))();"#,
        r#"(LEAF.reverse satisfies () => string[])();"#,
    ] {
        let source = format!("const LEAF = ['example', 'removed'];\n{call}");
        assert_eq!(mutated(&source), ["LEAF"], "{call}");
    }
}

#[test]
fn wrapped_non_mutating_member_callees_do_not_mutate() {
    let source = r#"
        const LEAF = ["example"] as const;
        (LEAF["at"] as (index: number) => string | undefined)(0);
        (LEAF.slice as (start?: number) => string[])(0);
    "#;
    assert_eq!(mutated(source), Vec::<String>::new());
}

#[test]
fn wrapped_call_arguments_and_member_writes_count_as_mutation() {
    assert_eq!(
        mutated(
            "const LEAF = ['example', 'removed'];\n\
             function receive(value: readonly string[]) {}\n\
             receive(LEAF as readonly string[]);",
        ),
        ["LEAF"]
    );
    assert_eq!(
        mutated(
            "const LEAF = ['example', 'removed'];\n\
             (LEAF as string[]).length = 0;",
        ),
        ["LEAF"]
    );
}

#[path = "mutation_tests/array_param.rs"]
mod array_param;
#[path = "mutation_tests/callback.rs"]
mod callback;
#[path = "mutation_tests/reduce.rs"]
mod reduce;
