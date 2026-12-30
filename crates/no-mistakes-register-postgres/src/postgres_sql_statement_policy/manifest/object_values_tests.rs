use super::facts::extract;
use super::object_values::{parse_object_values_flat, ObjectSpec, ObjectTarget, ObjectValuesCall};
use super::object_values_spans::safe_object_values_spans;
use no_mistakes_core::codebase::postgres::manifest_mutation::propagated_names;
use oxc_allocator::Allocator;
use oxc_ast::ast::{Declaration, Statement};
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use std::path::Path;

fn parse_first_init(source: &str) -> Result<String, String> {
    let allocator = Allocator::default();
    let parsed = no_mistakes_core::ast::parse(
        Path::new("manifest.mts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let semantic = SemanticBuilder::new().build(&parsed.program).semantic;
    let init = parsed
        .program
        .body
        .iter()
        .find_map(|stmt| match stmt {
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(decl) => decl.declarations[0].init.as_ref(),
                _ => None,
            },
            _ => None,
        })
        .expect("exported const init");
    match parse_object_values_flat(init, semantic.scoping()) {
        Some(ObjectValuesCall::Valid(ObjectTarget::Binding(name))) => Ok(format!("binding:{name}")),
        Some(ObjectValuesCall::Valid(ObjectTarget::Inline(ObjectSpec::Valid(entries)))) => {
            Ok(format!("inline:{}", entries.len()))
        }
        Some(ObjectValuesCall::Valid(ObjectTarget::Inline(ObjectSpec::Invalid(reason))))
        | Some(ObjectValuesCall::Invalid(reason)) => Err(reason),
        None => Err("none".into()),
    }
}

fn mutated(source: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = no_mistakes_core::ast::parse(
        Path::new("manifest.mts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let semantic = SemanticBuilder::new().build(&parsed.program).semantic;
    let spans = safe_object_values_spans(&parsed.program, semantic.scoping());
    let mut names = propagated_names(&parsed.program, semantic.scoping(), spans)
        .mutated
        .into_iter()
        .collect::<Vec<_>>();
    names.sort();
    names
}

#[test]
fn parses_invalid_object_values_shapes_with_specific_reasons() {
    for (source, expected) in [
        (
            "export const M = Object.values().flat();",
            "exactly one argument",
        ),
        (
            "export const M = Object.values(a, b).flat();",
            "exactly one argument",
        ),
        (
            "export const M = Object.values(...a).flat();",
            "exactly one argument",
        ),
        (
            "export const M = Object.values(getShards()).flat();",
            "static object literal or binding",
        ),
        (
            "export const M = Object.values({ ...getObj() }).flat();",
            "spread property is not supported",
        ),
        (
            "export const M = Object.values({ [getKey()]: ['a'] }).flat();",
            "computed property key is not static",
        ),
        (
            "export const M = Object.values({ 0: ['a'] }).flat();",
            "static identifier or string literal",
        ),
        (
            "export const M = Object.values({ [k]() { return ['a']; } }).flat();",
            "method or accessor",
        ),
        (
            r#"export const M = Object.values({ "\ud800": ['a'] }).flat();"#,
            "unpaired surrogate",
        ),
        (
            "export const M = (Object?.values(a)).flat();",
            "optional chaining",
        ),
        (
            "export const M = Object.values?.(a).flat();",
            "optional chaining",
        ),
        (
            "export const M = Object.values(a).flat?.();",
            "optional chaining",
        ),
    ] {
        let err = parse_first_init(source).expect_err(source);
        assert!(err.contains(expected), "{source} -> {err}");
    }
}

#[test]
fn object_rest_destructuring_and_nested_safe_spans_track_mutations() {
    let rest_mutated = r#"
        const SHARDS = { feeds: ['a'] };
        const { ...copy } = SHARDS;
        copy.feeds.push('b');
        export const M = Object.values(SHARDS).flat();
    "#;
    let allocator = Allocator::default();
    let parsed = no_mistakes_core::ast::parse(
        Path::new("manifest.mts"),
        &allocator,
        rest_mutated,
        SourceType::ts(),
    );
    let facts = extract(&parsed.program);
    assert!(facts.mutated.contains("SHARDS"), "{:?}", facts.mutated);

    let nested_clean = r#"
        const SUB = { a: ['x'] } as const;
        const SHARDS = { feeds: ['y', ...Object.values(SUB).flat()] } as const;
        export const M = Object.values({ inner: ['z', ...Object.values(SUB).flat()] }).flat();
    "#;
    assert!(mutated(nested_clean).is_empty());

    let scalar_destructure = r#"
        const OBJ = { tag: 'x', feeds: ['a'] } as const;
        let { tag } = OBJ;
        tag = 'y';
        export const M = Object.values(OBJ).flat();
    "#;
    let allocator2 = Allocator::default();
    let parsed2 = no_mistakes_core::ast::parse(
        Path::new("manifest.mts"),
        &allocator2,
        scalar_destructure,
        SourceType::ts(),
    );
    let facts2 = extract(&parsed2.program);
    assert!(!facts2.mutated.contains("OBJ"), "{:?}", facts2.mutated);
}
