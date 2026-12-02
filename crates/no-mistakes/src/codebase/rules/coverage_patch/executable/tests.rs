use super::{first_executable_changed_line, rust, typescript};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

#[test]
fn rust_declaration_only_items_have_no_executable_spans() {
    let source = r#"
#![allow(dead_code)]
//! Module doc.

extern crate core;
use std::fmt::Debug;

pub mod external;

extern "C" {
    fn ffi_call();
}

#[derive(Debug)]
pub struct Record {
    pub value: u32,
}

pub enum Mode {
    Fast = 1,
    Slow = 2,
}

pub union Bits {
    pub raw: u32,
}

pub type Alias = Record;

pub trait Contract {
    type Output;
    const LIMIT: usize;
    fn check(&self) -> Self::Output;
}

impl Contract for Record {
    type Output = u32;
}

mod decl_only {
    use super::Alias;
    pub type Inner = Alias;
}
"#;
    assert_eq!(rust::executable_spans(source), Some(Vec::new()));
}

#[test]
fn rust_executable_constructs_report_exact_line_spans() {
    let source = concat!(
        "/// outer doc\n",                                   // 1
        "#[inline]\n",                                       // 2
        "pub fn top() -> u32 {\n",                           // 3
        "    1\n",                                           // 4
        "}\n",                                               // 5
        "pub const ANSWER: u32 = 42;\n",                     // 6
        "pub static COUNT: u32 = 0;\n",                      // 7
        "macro_rules! noop {\n",                             // 8
        "    () => {};\n",                                   // 9
        "}\n",                                               // 10
        "noop!();\n",                                        // 11
        "fn without_body();\n",                               // 12 (Item::Verbatim)
        "mod inner {\n",                                     // 13
        "    pub fn nested() {}\n",                          // 14
        "}\n",                                               // 15
        "struct S;\n",                                       // 16
        "impl S {\n",                                        // 17
        "    type Assoc = ();\n",                            // 18 (non-exec)
        "    const K: u32 = 1;\n",                           // 19
        "    fn m(&self) {}\n",                              // 20
        "    noop!();\n",                                    // 21
        "    fn omitted();\n",                               // 22 (ImplItem::Verbatim)
        "}\n",                                               // 23
        "trait T {\n",                                       // 24
        "    type Assoc;\n",                                 // 25 (non-exec)
        "    const NO_DEF: u32;\n",                          // 26 (non-exec)
        "    const WITH_DEF: u32 = 7;\n",                    // 27
        "    fn sig_only(&self);\n",                         // 28 (non-exec)
        "    fn defaulted(&self) {\n",                       // 29
        "        let _ = 1;\n",                              // 30
        "    }\n",                                           // 31
        "    noop!();\n",                                    // 32
        "    const GEN<const N: usize>: usize = N;\n",       // 33 (TraitItem::Verbatim)
        "}\n",                                               // 34
    );
    assert_eq!(
        rust::executable_spans(source),
        Some(vec![
            (3, 5),
            (6, 6),
            (7, 7),
            (8, 10),
            (11, 11),
            (12, 12),
            (14, 14),
            (19, 19),
            (20, 20),
            (21, 21),
            (22, 22),
            (27, 27),
            (29, 31),
            (32, 32),
            (33, 33),
        ])
    );
    assert_eq!(rust::executable_spans("fn broken("), None);
}

#[test]
fn typescript_declaration_only_constructs_have_no_executable_spans() {
    let source = r#"
// Comment only
;
import type { A } from './a';
import type Legacy = require('./legacy');
export type * from './a';
export type { A };
export { type A };
export {};
export type { B } from './b';
export default interface DefaultInterface {
  id: string;
}
export as namespace LibGlobal;
export type Alias = string;
export interface Options {
  flag: boolean;
}
declare global {
  interface Window {
    marker: boolean;
  }
}
declare module 'virtual:mod' {
  export const value: number;
}
declare namespace AmbientNs {
  export const x: number;
}
namespace TypeOnlyNs {
  export type Inner = number;
}
namespace Nested.TypeOnly {
  export interface Deep {}
}
declare function ambientFn(): void;
function overloadSig(x: number): number;
declare class AmbientClass {}
declare const AMBIENT_CONST: number;
declare enum AmbientEnum {
  A,
}
export declare const EXPORTED_AMBIENT: number;
"#;
    assert_eq!(
        typescript::executable_spans(Path::new("src/types.ts"), Arc::from(source)),
        Some(Vec::new())
    );
    assert_eq!(
        typescript::executable_spans(
            Path::new("src/types.d.ts"),
            Arc::from("export function declared(): void;\n")
        ),
        Some(Vec::new())
    );
    assert_eq!(
        typescript::executable_spans(Path::new("src/broken.ts"), Arc::from("export const = ;")),
        None
    );
}

#[test]
fn typescript_executable_constructs_report_line_spans() {
    let source = concat!(
        "import './side-effect';\n",                // 1
        "import {} from './empty-side-effect';\n",  // 2
        "import { value } from './value';\n",       // 3
        "import def from './default';\n",           // 4
        "import LegacyVal = require('./legacy');\n", // 5
        "export * from './all';\n",                 // 6
        "export { value };\n",                      // 7
        "export { value as v } from './value';\n",  // 8
        "export {} from './re-export-side';\n",     // 9
        "export default 1;\n",                      // 10
        "export const x = 1;\n",                    // 11
        "export function run() {\n",                // 12
        "  return x;\n",                            // 13
        "}\n",                                      // 14
        "class Runtime {}\n",                       // 15
        "enum Kind { A }\n",                        // 16
        "namespace Nested.Exec {\n",                // 17
        "  export type OnlyType = number;\n",       // 18 (non-exec)
        "  export const y = 2;\n",                  // 19
        "}\n",                                      // 20
        "export namespace SingleExec {\n",          // 21
        "  export const z = 3;\n",                  // 22
        "}\n",                                      // 23
        "void def;\n",                              // 24
        "void LegacyVal;\n",                        // 25
        "export default function f(x: number): number;\n", // 26 (non-exec overload)
        "export default function f(x: number) {\n", // 27
        "  return x;\n",                            // 28
        "}\n",                                      // 29
        "import { type SideA } from './effects';\n", // 30 (verbatimModuleSyntax side effect)
        "export { type SideB } from './effects';\n", // 31 (verbatimModuleSyntax side effect)
    );
    assert_eq!(
        typescript::executable_spans(Path::new("src/exec.ts"), Arc::from(source)),
        Some(vec![
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 5),
            (6, 6),
            (7, 7),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 11),
            (12, 14),
            (15, 15),
            (16, 16),
            (17, 17),
            (19, 19),
            (21, 21),
            (22, 22),
            (24, 24),
            (25, 25),
            (27, 29),
            (30, 30),
            (31, 31),
        ])
    );
}

#[test]
fn first_executable_changed_line_fails_closed_for_unsupported_or_unreadable_files() {
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let added = BTreeSet::from([3, 7]);
    let root = Path::new("/nonexistent-coverage-patch-root");

    // Unsupported extension fails closed without reading from disk.
    assert_eq!(
        first_executable_changed_line(root, "src/script.py", &added, 3, &sources),
        Some(3)
    );
    assert_eq!(sources.physical_read_count(), 0);

    // Unreadable supported file fails closed via SourceStore.
    assert_eq!(
        first_executable_changed_line(root, "src/missing.rs", &added, 3, &sources),
        Some(3)
    );
    assert_eq!(sources.physical_read_count(), 1);
}
