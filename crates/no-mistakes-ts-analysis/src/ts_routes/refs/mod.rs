use crate::text::byte_offset_to_line;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, AssignmentExpression, BindingPattern, BlockStatement,
    CallExpression, CatchClause, Class, Expression, ForInStatement, ForOfStatement, ForStatement,
    ForStatementInit, ForStatementLeft, Function, FunctionBody, ImportDeclarationSpecifier,
    JSXAttribute, JSXAttributeName, JSXAttributeValue, JSXExpression, ObjectProperty,
    ObjectPropertyKind, Program, PropertyKey, Statement, StaticBlock, SwitchStatement,
    TSModuleBlock, TemplateLiteral, VariableDeclarationKind, WhileStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::SourceType;
use oxc_syntax::operator::BinaryOperator;
use oxc_syntax::scope::ScopeFlags;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;
include!("types.rs");
include!("import_bindings.rs");
include!("playwright_bindings.rs");
include!("playwright_custom_fixtures.rs");
include!("playwright_param_bindings.rs");
include!("playwright_hook_bindings.rs");
include!("playwright_client.rs");
include!("playwright_requests.rs");
include!("playwright_exports.rs");
include!("scope_bindings.rs");
include!("shadowing.rs");
include!("patterns.rs");
include!("shared_bindings.rs");
include!("helper_bindings.rs");
include!("helper_scope_bindings.rs");
include!("helper_bindings_namespace_aliases.rs");
include!("helper_patterns.rs");
include!("helper_patterns_defs.rs");
include!("helper_patterns_aliases.rs");
include!("helper_patterns_assign.rs");
include!("helper_patterns_env.rs");
include!("helper_patterns_body.rs");
include!("helper_patterns_eval.rs");
include!("helper_patterns_call.rs");
include!("helper_patterns_returns.rs");
include!("helper_patterns_switch.rs");
include!("helper_patterns_template.rs");
include!("helper_patterns_try.rs");
include!("helper_patterns_utils.rs");
include!("helper_refs.rs");
include!("helper_refs_import_wrappers.rs");
include!("helper_refs_context.rs");
include!("helper_refs_context_callees.rs");
include!("helper_refs_context_summary.rs");
include!("helper_refs_assignment_aliases.rs");
include!("visitor.rs");
include!("visitor_walk.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod helper_facts_context_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod helper_facts_exports_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod helper_facts_imports_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod helper_facts_optional_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod helper_facts_shapes_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod helper_facts_summary_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod playwright_bindings_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod playwright_request_forms_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod playwright_test_exports_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod visitor_tests;
