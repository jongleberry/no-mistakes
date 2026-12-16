//! TypeScript executor aliases and the runtime references they may reach.
use crate::fx::{FxHashMap, FxHashSet};
use crate::sql_identifier_syntax::{span, Span};
use no_mistakes_ts_facts::module_facts::TypeScriptModuleFacts;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, Program, TSType, TSTypeName, VariableDeclaration};
use oxc_ast_visit::{walk, Visit};

pub mod possible;
pub mod runtime;
pub mod strict;
pub mod typed;
