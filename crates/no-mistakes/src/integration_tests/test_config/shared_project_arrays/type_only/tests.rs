use super::type_only_local_names;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

#[test]
fn erased_names_exclude_runtime_declarations_and_merges() {
    let source = r#"
import "./side-effect";
import type ImportedType from "type-default";
import DefaultRuntime from "runtime-default";
import * as NamespaceRuntime from "runtime-namespace";
import { type InlineType, runtimeSpecifier } from "mixed";
import type TypeEquals = require("type-equals");
import ValueEquals = require("value-equals");
interface InterfaceOnly {}
type AliasOnly = string;
interface Merged {}
function Merged() {}
const runtimeValue = 1;
function runtimeFunction() {}
class RuntimeClass {}
enum RuntimeEnum { Value }
namespace RuntimeNamespace { export const value = 1; }
declare module "ambient" {}
declare global {}
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let names = type_only_local_names(&parsed.program);
    assert_eq!(
        names.into_iter().collect::<Vec<_>>(),
        [
            "AliasOnly",
            "ImportedType",
            "InlineType",
            "InterfaceOnly",
            "TypeEquals"
        ]
    );
}
