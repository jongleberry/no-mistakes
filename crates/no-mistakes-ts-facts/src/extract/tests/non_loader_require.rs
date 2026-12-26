use super::extract_import_facts_from_program_with_source;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

fn non_loader_lines(source: &str) -> Vec<usize> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs()).parse();
    let facts = extract_import_facts_from_program_with_source(&parsed.program, source);
    facts
        .namespaces
        .non_loader_require_offsets
        .into_iter()
        .map(|offset| {
            source[..offset as usize]
                .bytes()
                .filter(|&b| b == b'\n')
                .count()
                + 1
        })
        .collect()
}

#[test]
fn only_known_non_loader_require_targets_are_recorded() {
    let source = [
        "import { createRequire } from 'node:module';",
        "import { require as importedRequire } from './helper';",
        "function lookup(require) { return require('nock'); }",
        "function localFn() { function require(k) { return k; } return require('nock'); }",
        "function localArrow() { const require = (k) => k; return require('nock'); }",
        "const factory = { require(k) { return k; } };",
        "factory.require('nock');",
        "const mutated = { require(k) { return k; } };",
        "mutated.require = createRequire(import.meta.url);",
        "mutated.require('nock');",
        "const wrapped = { require: createRequire(import.meta.url) };",
        "wrapped.require('nock');",
        "module.require('nock');",
        "function withLet() { let require = createRequire(import.meta.url); return require('nock'); }",
        "function withVar() { var require = createRequire(import.meta.url); return require('nock'); }",
        "function reassigned() { let require = (k) => k; require = createRequire(import.meta.url); return require('nock'); }",
        "function defaulted(require = createRequire(import.meta.url)) { return require('nock'); }",
        "importedRequire('nock');",
    ]
    .join("\n");
    assert_eq!(non_loader_lines(&source), [3, 4, 5, 7]);
}
