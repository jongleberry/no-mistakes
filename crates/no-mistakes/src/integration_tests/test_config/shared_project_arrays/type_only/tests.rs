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
type DefaultFunctionMerge = string;
export default function DefaultFunctionMerge() {}
type HoistedVarMerge = string;
if (true) { var HoistedVarMerge = 1; }
type NestedVarOnly = string;
function container() { var NestedVarOnly = 1; }
type ArrowNestedOnly = string;
const arrow = () => { var ArrowNestedOnly = 1; };
type StaticNestedOnly = string;
class StaticBoundary { static { var StaticNestedOnly = 1; } }
type NamespaceNestedOnly = string;
namespace NamespaceBoundary { var NamespaceNestedOnly = 1; }
interface AmbientGlobalInterface {}
declare global { var AmbientGlobalInterface: string }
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
            "AmbientGlobalInterface",
            "ArrowNestedOnly",
            "ImportedType",
            "InlineType",
            "InterfaceOnly",
            "NamespaceNestedOnly",
            "NestedVarOnly",
            "StaticNestedOnly",
            "TypeEquals"
        ]
    );
}

#[test]
fn erased_names_include_default_interfaces_and_exclude_default_classes() {
    let allocator = Allocator::default();
    let class_source = r#"
type DefaultClassMerge = string;
export default class DefaultClassMerge {}
"#;
    let parsed = Parser::new(&allocator, class_source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert!(type_only_local_names(&parsed.program).is_empty());

    let interface_source = "export default interface DefaultInterfaceOnly {}";
    let parsed = Parser::new(&allocator, interface_source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(
        type_only_local_names(&parsed.program)
            .into_iter()
            .collect::<Vec<_>>(),
        ["DefaultInterfaceOnly"]
    );
}
