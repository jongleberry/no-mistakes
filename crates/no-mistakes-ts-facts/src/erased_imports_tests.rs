use super::collect;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

fn erased(source: &str, source_type: SourceType) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let candidates = collect(&parsed.program);
    candidates
        .modules
        .keys()
        .filter(|name| candidates.erased(name, &Default::default()))
        .cloned()
        .collect()
}

#[test]
fn an_import_used_only_as_a_type_is_erased() {
    for source in [
        "import { Shape } from './shapes'; export const one: Shape = make();",
        "import Shape from './shapes'; export function area(shape: Shape) {}",
        "import * as shapes from './shapes'; export type Side = shapes.Side;",
        "import { Shape } from './shapes'; export class Box implements Shape {}",
        "import { Shape } from './shapes'; export interface Box extends Shape {}",
        "import { Shape } from './shapes'; export const all = [] as Shape[];",
        "import { unit } from './shapes'; export type Unit = typeof unit;",
        "import { Shape } from './shapes'; export type { Shape };",
        "import { Shape } from './shapes'; export { type Shape };",
        "import { type Side, Shape } from './shapes'; export let one: Shape;",
        // TypeScript also removes an import that nothing uses.
        "import { Shape } from './shapes';",
    ] {
        assert_eq!(erased(source, SourceType::ts()), ["./shapes"], "{source}");
    }
}

#[test]
fn an_import_that_a_value_position_reads_is_kept() {
    for source in [
        "import { unit } from './shapes'; export const sides = unit.sides;",
        "import { unit } from './shapes'; export { unit };",
        "import { unit } from './shapes'; export default unit;",
        "import { Shape } from './shapes'; export class Box extends Shape {}",
        "import { unit, Shape } from './shapes'; export const one: Shape = unit;",
        // Two declarations of one module are judged together.
        "import { Shape } from './shapes'; import { unit } from './shapes'; let a: Shape = unit;",
        // No name is imported, so the module is loaded for its effects.
        "import './shapes';",
        "import {} from './shapes';",
        "import { Shape } from './shapes'; import './shapes'; let one: Shape;",
        "import { Shape } from './shapes'; export { unit } from './shapes'; let one: Shape;",
        "import { Shape } from './shapes'; export * from './shapes'; let one: Shape;",
        // These are type imports already.
        "import type { Shape } from './shapes'; let one: Shape;",
        "import { type Shape } from './shapes'; let one: Shape;",
    ] {
        assert!(erased(source, SourceType::ts()).is_empty(), "{source}");
    }
}

#[test]
fn a_jsx_element_reads_its_component_as_a_value() {
    let source = "import { Box } from './box'; import { Props } from './props';
        export const view = (props: Props) => <Box />;";
    assert_eq!(erased(source, SourceType::tsx()), ["./props"]);
}

#[test]
fn javascript_keeps_an_unused_import() {
    assert!(erased("import { Shape } from './shapes';", SourceType::mjs()).is_empty());
}

#[test]
fn classic_jsx_needs_the_default_factory() {
    let source = "import React from './react'; export const view = <div />;";
    assert!(erased(source, SourceType::tsx()).is_empty());
}
