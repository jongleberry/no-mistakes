use super::only_reads_symbol;
use oxc_ast::ast::{ImportDeclarationSpecifier, Statement};
use oxc_semantic::SemanticBuilder;
use std::path::Path;

fn is_only_read(source: &str, name: &str, strings: bool) -> bool {
    crate::ast::with_program(Path::new("case.mts"), source, |program, _| {
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic;
        let binding = program.body.iter().find_map(|stmt| {
            let Statement::ImportDeclaration(import) = stmt else {
                return None;
            };
            import
                .specifiers
                .iter()
                .flatten()
                .find_map(|spec| match spec {
                    ImportDeclarationSpecifier::ImportSpecifier(named)
                        if named.local.name.as_str() == name =>
                    {
                        Some(&named.local)
                    }
                    _ => None,
                })
        });
        binding
            .and_then(|binding| binding.symbol_id.get())
            .is_some_and(|id| only_reads_symbol(&semantic, id, strings, false))
    })
    .unwrap()
}

#[test]
fn numeric_index_reads_allowed_only_on_string_lists() {
    let read = "import { TABLES } from './tables.mjs';\nexport const first = TABLES[0];\n";
    let paren = "import { TABLES } from './tables.mjs';\nexport const first = TABLES[(0)];\n";
    let method =
        "import { TABLES } from './tables.mjs';\nexport const upper = TABLES[0].toUpperCase();\n";
    assert!(is_only_read(read, "TABLES", true));
    assert!(is_only_read(paren, "TABLES", true));
    assert!(is_only_read(method, "TABLES", true));
    assert!(!is_only_read(read, "TABLES", false));

    for bad in [
        "import { TABLES } from './tables.mjs';\nTABLES[0] = 'delta';\n",
        "import { TABLES } from './tables.mjs';\n(TABLES[0] as any) = 'delta';\n",
        "import { TABLES } from './tables.mjs';\nTABLES[0]++;\n",
        "import { TABLES } from './tables.mjs';\ndelete TABLES[0];\n",
        "import { TABLES } from './tables.mjs';\n[TABLES[0]] = ['delta'];\n",
        "import { TABLES } from './tables.mjs';\nexport const p = (i: number) => TABLES[i];\n",
        "import { TABLES } from './tables.mjs';\nexport const p = TABLES['push'];\n",
    ] {
        assert!(!is_only_read(bad, "TABLES", true), "expected refuse: {bad}");
    }
}

#[test]
fn find_reads_allow_safe_uses_and_refuse_escapes_or_writes() {
    let str_find = "import { PROVIDERS } from './p.mjs';\nexport const p = (x: string) => PROVIDERS.find(item => item === x);\n";
    assert!(is_only_read(str_find, "PROVIDERS", true));

    let safe_obj = "\
import { TARGETS } from './t.mjs';
export function run(name: string) {
  const row = TARGETS.find(entry => entry.table === name);
  if (!row) return;
  const { table, column } = row;
  return `${row.table}:${table}:${column}`;
}
";
    assert!(is_only_read(safe_obj, "TARGETS", false));

    for bad in [
        "\
import { TARGETS } from './t.mjs';
export function run(name: string) {
  const row = TARGETS.find(entry => entry.table === name);
  if (row) row.table = 'delta';
}
",
        "\
import { TARGETS } from './t.mjs';
export const row = TARGETS.find(entry => entry.table === 'alpha');
",
        "\
import { TARGETS } from './t.mjs';
export function run(name: string) {
  const row = TARGETS.find(entry => entry.table === name);
  return row;
}
",
        "\
import { TARGETS } from './t.mjs';
declare function sink(v: unknown): void;
export function run(name: string) {
  const row = TARGETS.find(entry => entry.table === name);
  sink(row);
}
",
        "\
import { TARGETS } from './t.mjs';
export function run(name: string) {
  let row = TARGETS.find(entry => entry.table === name);
  if (!row) return;
  return row.table;
}
",
        "\
import { TARGETS } from './t.mjs';
export function run(name: string) {
  const row = TARGETS.find(entry => entry.table === name);
  if (!row) return;
  const { ...rest } = row;
  return rest;
}
",
        "\
import { TARGETS } from './t.mjs';
export function run(name: string) {
  const row = TARGETS.find(entry => entry.table === name);
  if (!row) return;
  const { table } = (row ? row : row);
  return table;
}
",
    ] {
        assert!(
            !is_only_read(bad, "TARGETS", false),
            "expected refuse: {bad}"
        );
    }
}

#[test]
fn importer_evidence_trusts_destructured_find_field_passed_to_call() {
    let source = "\
import { TARGETS } from './targets.mjs';
declare function describe(table: string): void;
export function run(name: string) {
  const row = TARGETS.find(t => t.name === name);
  if (!row) return;
  const { table } = row;
  describe(table);
}
";
    let hazards = crate::ast::with_program(Path::new("case.mts"), source, |program, _| {
        super::super::collect(program, source, true)
            .expect("demanded evidence")
            .hazards
    })
    .unwrap();
    assert!(
        hazards.is_empty(),
        "expected TARGETS to remain trusted, got {} hazard(s)",
        hazards.len()
    );
}

#[test]
fn only_indexed_strings_can_be_passed_as_values() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/sql-closed-values/issue-8565/imported-names.mts"
    ));
    assert!(is_only_read(source, "names", true));
    assert!(!is_only_read(source, "names", false));
    for unsafe_use in [
        "function f(i: string) { const key = names[i]; log(key) }",
        "function f(i: number) { i++; const key = names[i]; log(key) }",
        "function f(i: number) { const key = names[i]; key() }",
        "function f(i: number) { const key = names[i]; log(names, key) }",
        "function f(i: number) { const key = names[i]; return key }",
    ] {
        let text = format!("import {{ names }} from './lists.mts';\n{unsafe_use}");
        assert!(!is_only_read(&text, "names", true), "{unsafe_use}");
    }
}

#[test]
fn sibling_calls_cannot_expose_the_string_tuple() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/sql-closed-values/issue-8565/imported-names.mts"
    ));
    for extra in [
        "",
        "publish(names)",
        "names[0] = 'other'",
        "names.push('other')",
    ] {
        let text = format!("{source}\n{extra}");
        let hazards = crate::ast::with_program(Path::new("case.mts"), &text, |program, _| {
            super::super::collect(program, &text, true).unwrap().hazards
        })
        .unwrap();
        assert_eq!(hazards.len(), 1);
        assert_eq!(hazards[0].strings_too, !extra.is_empty(), "{extra}");
    }
}

#[test]
fn string_search_and_array_copies_do_not_expose_the_list() {
    for usage in [
        "names.indexOf('dogs', 1)",
        "new Set(['extra', ...names])",
        "const copy = [...names]; copy.push('extra')",
    ] {
        let source = format!("import {{ names }} from './lists.mts'; {usage}");
        assert!(is_only_read(&source, "names", true), "{usage}");
        assert!(!is_only_read(&source, "names", false), "{usage}");
    }
}

#[test]
fn string_search_and_copy_do_not_excuse_other_uses() {
    for usage in [
        "const method = names.indexOf",
        "names.indexOf = replacement",
        "capture(...names)",
        "new Collection(...names)",
        "names.indexOf('dogs'); names.push('extra')",
        "const copy = [...names]; capture(names)",
    ] {
        let source = format!("import {{ names }} from './lists.mts'; {usage}");
        assert!(!is_only_read(&source, "names", true), "{usage}");
    }
}
