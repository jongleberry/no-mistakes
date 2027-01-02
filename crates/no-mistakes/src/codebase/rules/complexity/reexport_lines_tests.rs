use super::{collect, has_ambiguous_line_terminators};
use std::collections::BTreeSet;
use std::path::Path;

fn collect_for(name: &str, source: &str) -> Option<BTreeSet<u32>> {
    no_mistakes_ts_facts::ast::with_program(Path::new(name), source, |program, src| {
        collect(program, src)
    })
    .unwrap()
}

#[test]
fn excludes_specifier_and_type_reexports_only() {
    let source = [
        "export { value as v1 } from './input.mts';",
        "export * from './input.mts';",
        "export * as ns from './input.mts';",
        "export type { Foo } from './input.mts';",
        "export { type Bar } from './input.mts';",
        "export type {} from './input.mts';",
        "export type * from './input.mts';",
        "export type * as Types from './input.mts';",
        "export type Local = { id: string };",
        "export type { Local };",
        "export { type Local as LocalAlias };",
        "export { a } from './a'; start();",
        "export {",
        "  one,",
        "  two,",
        "} from './a';",
        "export {",
        "  three,",
        "} from './a'; start();",
        "const local = 1;",
        "export { local };",
        "export { local as renamed, type Local };",
        "export {} from './side-effect.mts';",
        "import './side-effect.mts';",
        "export { value } from './input.mts';;",
        "// export { fake } from './a';",
        "const text = \"export * from './a'\";",
        "const tpl = `",
        "export { fake } from './a';",
        "`;",
        "export const run = () => 1;",
        "export interface LocalInterface { id: string }",
        "export interface MultiLineInterface {",
        "  id: string;",
        "}",
        "export interface MixedInterface { id: string }; start();",
        "",
    ]
    .join("\n");

    let lines = collect_for("barrel.mts", &source).unwrap();
    let expected = BTreeSet::from([
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 14, 15, 16, 17, 18, 25, 32, 33, 34, 35,
    ]);
    assert_eq!(lines, expected);
}

#[test]
fn handles_directives_mixed_with_reexports() {
    let source = "\"use strict\"; export { value } from './input.mts';\nexport * from './a';\n";
    let lines = collect_for("directive.mts", source).unwrap();
    assert_eq!(lines, BTreeSet::from([2]));
}

#[test]
fn handles_empty_local_export_and_lone_semicolon() {
    let source = "export {};\n;\nexport { x } from './x';\n";
    let lines = collect_for("empty.mts", source).unwrap();
    assert_eq!(lines, BTreeSet::from([3]));
}

#[test]
fn handles_crlf_and_multibyte_text() {
    let source = "// café 日本語\r\nexport { value as 日本語 } from './input.mts';\r\nexport const label = 'héllo 🚀'; export { value as x } from './input.mts';\r\nexport * from './input.mts';\r\n";
    assert!(!has_ambiguous_line_terminators(source));
    let lines = collect_for("crlf.mts", source).unwrap();
    assert_eq!(lines, BTreeSet::from([2, 4]));
}

#[test]
fn rejects_bare_cr_and_unicode_line_separators() {
    for source in [
        "export * from './a';\rconst x = 1;",
        "export * from './a';\r",
        "export * from './a';\u{2028}const x = 1;",
        "export * from './a';\u{2029}const x = 1;",
    ] {
        assert!(has_ambiguous_line_terminators(source), "{source:?}");
        assert_eq!(collect_for("bad.mts", source), None, "{source:?}");
    }
}

#[test]
fn structural_lines_preserves_trailing_bare_cr_behavior() {
    let trailing_cr = "export function run(\n  value: number,\n) {\n  return value;\n}\r";
    let lines = no_mistakes_ts_facts::ast::with_program(
        Path::new("trailing-cr.mts"),
        trailing_cr,
        |program, src| super::super::structural_lines::collect(program, src),
    )
    .unwrap();
    assert_eq!(lines, BTreeSet::from([1, 2, 3]));

    let interior_cr = "export function run(\r  value: number,\n) {\n  return value;\n}\n";
    let lines = no_mistakes_ts_facts::ast::with_program(
        Path::new("interior-cr.mts"),
        interior_cr,
        |program, src| super::super::structural_lines::collect(program, src),
    )
    .unwrap();
    assert!(lines.is_empty());
}
