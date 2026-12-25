use crate::text::byte_offset_to_line;
use anyhow::{bail, Result};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    AssignmentOperator, AssignmentTarget, BindingIdentifier, BindingPattern, Declaration,
    ExportAllDeclaration, ExportDeclaration, ExportDefaultDeclaration,
    ExportDefaultDeclarationKind, ExportFromDeclaration, ExportNamedDeclaration, Expression,
    ImportDeclaration, ImportDeclarationSpecifier, ObjectPropertyKind, Program, PropertyKey,
    SimpleAssignmentTarget, Statement, TSExportAssignment, TSImportEqualsDeclaration,
    TSModuleReference, UnaryOperator, VariableDeclaration, VariableDeclarationKind,
};
use oxc_span::SourceType;
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
include!("ts_symbols/types.rs");
include!("ts_symbols/imports.rs");
include!("ts_symbols/local_types.rs");
include!("ts_symbols/export_named.rs");
include!("ts_symbols/export_other.rs");
include!("ts_symbols/commonjs.rs");
include!("ts_symbols/pure_barrel.rs");

mod reexports;
pub use reexports::{
    export_public_name, find_runtime_export, runtime_export_origin, runtime_exports,
    runtime_star_sources, ExportOrigin,
};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "ts_symbols/commonjs_incomplete_tests.rs"]
mod commonjs_incomplete_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "ts_symbols/commonjs_tests.rs"]
mod commonjs_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "ts_symbols/commonjs_ts_tests.rs"]
mod commonjs_ts_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "ts_symbols/export_forms_tests.rs"]
mod export_forms_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "ts_symbols/member_reads_tests.rs"]
mod member_reads_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "ts_symbols/passed_on_tests.rs"]
mod passed_on_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "ts_symbols/reexports_tests.rs"]
mod reexports_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
