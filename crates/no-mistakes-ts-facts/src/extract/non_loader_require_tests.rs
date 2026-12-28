use super::collect;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

fn lines_for(source: &str, offsets: Vec<u32>) -> Vec<usize> {
    offsets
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

fn classify_lines(source: &str) -> (Vec<usize>, Vec<usize>) {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs()).parse();
    let targets = collect(&parsed.program);
    (
        lines_for(source, targets.non_loader),
        lines_for(source, targets.proven_loader),
    )
}

#[test]
fn only_known_non_loader_and_proven_loader_targets_are_recorded() {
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
        "function identity(x) { return x; }",
        "function aliased() { const require = identity; return require('nock'); }",
        "const objAlias = { require: identity };",
        "objAlias.require('nock');",
        "class Helper { require(x) { return x; } }",
        "const helper = new Helper();",
        "helper.require('nock');",
        "function cyclic() { const a = b; const b = a; const require = a; return require('nock'); }",
        "({ require(k) { return k; } }).require('nock');",
        "(new Helper()).require('nock');",
        "class Sub extends Helper { require(k) { return k; } }",
        "(new Sub()).require('nock');",
        "class Mut { constructor(r) { this.require = r; } require(k) { return k; } }",
        "(new Mut(createRequire(import.meta.url))).require('nock');",
        "class Field { require = createRequire(import.meta.url); }",
        "(new Field()).require('nock');",
        "const sp = { require(k) { return k; }, ...other };",
        "sp.require('nock');",
        "const comp = { require(k) { return k; }, [k]: x };",
        "comp.require('nock');",
        "const getter = { get require() { return createRequire(import.meta.url); } };",
        "getter.require('nock');",
        "const dynMethod = { require(k) { return k; }, [k]() {} };",
        "dynMethod.require('nock');",
        "function paramObj(o) { o.require('nock'); }",
        "const nonObj = 42;",
        "nonObj.require('nock');",
        "(new (getHelper())()).require('nock');",
        "class Self { require(k) { return k; } run() { return this.require('nock'); } }",
        "class StaticHelper { static require(k) { return k; } }",
        "StaticHelper.require('nock');",
        "function freeThis() { return this.require('nock'); }",
        "class StaticSub extends StaticHelper { static require(k) { return k; } }",
        "StaticSub.require('nock');",
        "registry.require('nock');",
        "function overwrittenToFn() { let require = createRequire(import.meta.url); require = (k) => k; return require('nock'); }",
        "function condOverwritten(c) { let require = createRequire(import.meta.url); if (c) { require = (k) => k; } return require('nock'); }",
        "function condLoader(c) { let require = (k) => k; if (c) { require = createRequire(import.meta.url); } return require('nock'); }",
        "function closureLoader() { let require = (k) => k; const init = () => { require = createRequire(import.meta.url); }; return require('nock'); }",
        "function loopOverwrite() { let require = (k) => k; require = createRequire(import.meta.url); for (let i = 0; i < 2; i++) { require('nock'); require = (k) => k; } }",
        "const wrappedOverwritten = { require: createRequire(import.meta.url) }; wrappedOverwritten.require = (k) => k; wrappedOverwritten.require('nock');",
        "const condMutated = { require(k) { return k; } }; if (globalThis.x) { condMutated.require = createRequire(import.meta.url); } condMutated.require('nock');",
        "const lateMutated = { require(k) { return k; } }; lateMutated.require('nock'); lateMutated.require = createRequire(import.meta.url);",
        "let reassignedObj = { require: createRequire(import.meta.url) }; reassignedObj = { require: (k) => k }; reassignedObj.require('nock');",
        "function logicalAssign() { let require = (k) => k; require ||= createRequire(import.meta.url); return require('nock'); }",
        "const logicalObj = { require: (k) => k }; logicalObj.require ||= createRequire(import.meta.url); logicalObj.require('nock');",
        "const escapedBox = { require: createRequire(import.meta.url) }; const aliasBox = escapedBox; aliasBox.require = (k) => k; escapedBox.require('nock');",
        "export const exportedBox = { require: createRequire(import.meta.url) }; exportedBox.require('nock');",
        "const passedBox = { require: createRequire(import.meta.url) }; mutateBox(passedBox); passedBox.require('nock');",
    ]
    .join("\n");
    let (non_loader, proven_loader) = classify_lines(&source);
    assert_eq!(non_loader, [4, 5, 7, 20, 22, 25, 27, 28, 47, 49]);
    assert_eq!(proven_loader, [10, 12, 13, 14, 15, 16]);
}

#[test]
fn jsx_text_require_is_recorded_and_jsx_expression_is_not() {
    let source = [
        "const hint = <p>require('nock')</p>;",
        "const live = <p>{module.require('nock')}</p>;",
    ]
    .join("\n");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::jsx()).parse();
    let targets = collect(&parsed.program);
    assert_eq!(lines_for(&source, targets.non_loader), [1]);
    assert_eq!(lines_for(&source, targets.proven_loader), [2]);
}

#[test]
fn ts_import_equals_records_exact_require_offset() {
    let source = [
        "import helper = require('./helper'); function lookup(require: (k: string) => string) { return require('nock'); }",
        "import type erased = require('nock');",
    ]
    .join("\n");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
    let targets = collect(&parsed.program);
    let helper_offset = source.find("require('./helper')").unwrap() as u32;
    let erased_offset = source.rfind("require('nock');").unwrap() as u32;
    assert_eq!(targets.proven_loader, [helper_offset]);
    assert_eq!(targets.non_loader, [erased_offset]);
}

#[test]
fn mutated_module_and_default_import_require_are_not_proven_loaders() {
    for source in [
        "import Module from 'node:module'; Module.require = (k) => k; Module.require('nock');",
        "import Module from 'node:module'; Module.createRequire = () => (k) => k; let require = Module.createRequire(import.meta.url); require('nock');",
        "import { createRequire } from 'node:module'; function lookup(require, reset) { if (reset) require = createRequire(import.meta.url); return require('nock'); }",
        "module.require = (k) => k; module.require('nock');",
        "module = { require: (k) => k }; module.require('nock');",
        "const M = require('node:module'); M.createRequire = () => (k) => k; const box = { require: require('node:module').createRequire(__filename) }; box.require('nock');",
        "delete module.require; module.require('nock');",
    ] {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::mjs()).parse();
        let targets = collect(&parsed.program);
        assert!(
            targets.proven_loader.is_empty(),
            "{source}: {:?}",
            targets.proven_loader
        );
        assert!(
            targets.non_loader.is_empty(),
            "{source}: {:?}",
            targets.non_loader
        );
    }
}

#[test]
fn dynamic_require_targets_evaluate_shapes() {
    let source = [
        "import { createRequire } from 'node:module';",
        "const part = String(x);",
        "const dir = './fixtures';",
        "const factory = { require(k) { return k; } };",
        "const direct = createRequire(import.meta.url);",
        "require(`nock/${part}`);",
        "require('nock' + part);",
        "require('nock' + '-helper');",
        "require('nock-' + part);",
        "require(`${dir}/${part}`);",
        "factory.require(`nock/${part}`);",
        "require('nock');",
        "direct(`nock/${part}`);",
    ]
    .join("\n");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::mjs()).parse();
    let targets = collect(&parsed.program);
    let rows: Vec<_> = targets
        .dynamic_targets
        .into_iter()
        .map(|t| (lines_for(&source, vec![t.offset])[0], t.shapes))
        .collect();
    assert_eq!(
        rows,
        vec![
            (6, vec![(false, "nock/".into())]),
            (7, vec![(false, "nock".into())]),
            (8, vec![(true, "nock-helper".into())]),
            (9, vec![(false, "nock-".into())]),
            (10, vec![(false, "./fixtures/".into())]),
            (13, vec![(false, "nock/".into())]),
        ]
    );
}

#[test]
fn replaced_members_are_not_proven_local_helpers() {
    let source = include_str!("../../../../test-cases/rules/integration-test-no-mocks/replaced-require/integration-tests/member.mts");
    let (non_loader, proven_loader) = classify_lines(source);
    assert_eq!(non_loader, [18]);
    assert!(proven_loader.is_empty());
}
