use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use anyhow::Result;
use oxc_ast::ast::{
    AccessorProperty, Argument, ArrowFunctionExpression, AssignmentExpression, AssignmentTarget,
    BinaryExpression, BinaryOperator, BindingPattern, BlockStatement, CallExpression, CatchClause,
    Class, ClassElement, ComputedMemberExpression, Declaration, ExportAllDeclaration,
    ExportDeclaration, ExportDefaultDeclaration, ExportDefaultDeclarationKind,
    ExportFromDeclaration, ExportNamedDeclaration, Expression, ForStatementLeft, FormalParameters,
    Function, IdentifierReference, ImportDeclaration, ImportDeclarationSpecifier, ImportExpression,
    JSXOpeningElement, MethodDefinition, MethodDefinitionKind, ModuleExportName, NewExpression,
    ObjectExpression, ObjectMethodKind, ObjectMethodProperty, ObjectProperty, ObjectPropertyKind,
    Program, PropertyDefinition, Statement, StaticBlock, StaticMemberExpression, TSEnumDeclaration,
    TSImportType, TSInterfaceDeclaration, TSModuleBlock, TSModuleReference, TSNamespaceDeclaration,
    TSNamespaceDeclarationBody, TSQualifiedName, TSTypeAliasDeclaration, TSTypeName,
    TSTypeParameter, TSTypeParameterDeclaration, TSTypeReference, TaggedTemplateExpression,
    VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

include!("extract_types.rs");
#[path = "extract_value_flow.rs"]
mod extract_value_flow;
include!("extract_per_item.rs");
include!("extract_capped_cursor.rs");
include!("extract_capped_cursor_arguments.rs");
include!("extract_capped_cursor_guards.rs");
include!("extract_bounded_domains.rs");
include!("extract_bounded_array_aliases.rs");
include!("extract_bounded_predeclare.rs");
include!("extract_bounded_sql_tags.rs");
include!("extract_bounded_sql_tags_helpers.rs");
include!("extract_bounded_proofs.rs");
include!("extract_bounded_types.rs");
include!("extract_bounded_invalidation.rs");
include!("extract_bounded_bodies.rs");
include!("extract_bounded_loops.rs");
include!("extract_bounded_clamp.rs");
include!("extract_bounded_math.rs");
include!("extract_bounded_counter_writes.rs");
include!("extract_bounded_counters.rs");
include!("extract_bounded_chunk_args.rs");
include!("extract_bounded_chunk_flow.rs");
include!("extract_bounded_chunk_scope.rs");
include!("extract_bounded_chunk_bindings.rs");
include!("extract_bounded_chunk_mapper.rs");
include!("extract_bounded_chunk_mapper_branches.rs");
include!("extract_bounded_chunk_mapper_values.rs");
include!("extract_bounded_chunk_escapes.rs");
include!("extract_keyset_pages.rs");
include!("extract_keyset_sql.rs");
include!("extract_replacements.rs");

include!("extract_import_facts.rs");

include!("extract_import_extractor.rs");

include!("extract_entrypoints.rs");
include!("extract_callable_assignments_finish.rs");
include!("extract_entrypoints_predeclare.rs");
include!("extract_namespace_facts.rs");
include!("extract_namespace_scan.rs");
include!("extract_namespace_locals.rs");
include!("extract_namespace_walk.rs");
include!("extract_namespace_uses.rs");
include!("extract_export_names.rs");
include!("extract_collector.rs");
include!("extract_visit_effects.rs");
include!("extract_visit_tail.rs");
include!("extract_visit_type_and_expression_methods.rs");
#[path = "extract_held_client.rs"]
mod extract_held_client;
#[path = "extract_held_client_binding.rs"]
mod extract_held_client_binding;
#[path = "extract_held_client_class.rs"]
mod extract_held_client_class;
#[cfg(test)]
#[path = "extract_held_client_class_tests.rs"]
mod extract_held_client_class_tests;
#[path = "extract_held_client_closure.rs"]
mod extract_held_client_closure;
#[path = "extract_held_client_closure_scan.rs"]
mod extract_held_client_closure_scan;
#[cfg(test)]
#[path = "extract_held_client_closure_scan_tests.rs"]
mod extract_held_client_closure_scan_tests;
#[path = "extract_held_client_destructure.rs"]
mod extract_held_client_destructure;
#[cfg(test)]
#[path = "extract_held_client_destructure_tests.rs"]
mod extract_held_client_destructure_tests;
#[path = "extract_held_client_destructure_writes.rs"]
mod extract_held_client_destructure_writes;
#[cfg(test)]
#[path = "extract_held_client_destructure_writes_tests.rs"]
mod extract_held_client_destructure_writes_tests;
#[path = "extract_held_client_flow.rs"]
mod extract_held_client_flow;
#[path = "extract_held_client_flow_control.rs"]
mod extract_held_client_flow_control;
mod extract_held_client_flow_exits;
#[path = "extract_held_client_helpers.rs"]
mod extract_held_client_helpers;
#[path = "extract_held_client_hold.rs"]
mod extract_held_client_hold;
#[cfg(test)]
#[path = "extract_held_client_hold_tests.rs"]
mod extract_held_client_hold_tests;
#[path = "extract_held_client_release.rs"]
mod extract_held_client_release;
#[cfg(test)]
#[path = "extract_held_client_tests.rs"]
mod extract_held_client_tests;
pub use extract_held_client::{HeldClientCheckout, HeldClientFacts, HeldClosureGuard};
#[path = "extract_scoped_handles.rs"]
mod extract_scoped_handles;
pub use extract_scoped_handles::{ScopedHandle, ScopedHandles};
include!("extract_visit.rs");
include!("extract_visit_callables.rs");
include!("extract_visit_modules.rs");
include!("extract_visit_exports.rs");
#[path = "extract_collector_import_push.rs"]
mod extract_collector_import_push;
#[path = "extract_collector_resource_roots.rs"]
mod extract_collector_resource_roots;
include!("extract_collector_scopes.rs");
include!("extract_anonymous_scope.rs");
include!("extract_object_spread_helpers.rs");
include!("extract_call_apply_helpers.rs");
include!("extract_collector_methods.rs");
include!("extract_visit_members.rs");
include!("extract_visit_aggregates.rs");
include!("extract_class_heritage_helpers.rs");
include!("extract_static_getter_helpers.rs");
include!("extract_inline_accessor_helpers.rs");
include!("extract_inline_spread_helpers.rs");
include!("extract_object_getter_helpers.rs");
include!("extract_class_eager_helpers.rs");
include!("extract_class_decorators.rs");
include!("extract_class_static_decorators.rs");
include!("extract_class_callable_helpers.rs");
include!("extract_visit_object_references.rs");
include!("extract_collector_aliases.rs");
#[path = "extract_collector_aggregate_aliases.rs"]
mod extract_collector_aggregate_aliases;
include!("extract_collector_deferred_aliases.rs");
include!("extract_visit_helpers.rs");
include!("extract_callable_scope_helper.rs");
include!("extract_visit_variables.rs");
include!("extract_control_flow_scopes.rs");
include!("extract_loop_assignment_scopes.rs");
include!("extract_receiver_regions.rs");
include!("extract_execution.rs");
include!("extract_call_eligibility.rs");
include!("extract_import_execution.rs");
include!("extract_switch_eligibility.rs");
include!("extract_receiver_assignment_helpers.rs");
include!("extract_default_helpers.rs");
include!("extract_object_scope_helpers.rs");
include!("extract_resource_scopes.rs");
include!("extract_type_scope_helpers.rs");
mod extract_visit_hoist;
use extract_visit_hoist::{
    has_hoisted_var_binding, predeclare_function_declarations, predeclare_hoisted_var_bindings,
    walk_arrow_function_with_body_bindings, walk_function_with_body_bindings,
};
include!("extract_visit_types.rs");
include!("extract_binding_helpers.rs");
include!("extract_commonjs_bindings.rs");
include!("extract_syntax_helpers.rs");
#[path = "extract_module_kind_helpers.rs"]
mod extract_module_kind_helpers;
use extract_module_kind_helpers::{
    export_named_declaration_kind_and_mix, import_declaration_kind_and_mix,
};
include!("extract_created_require.rs");
include!("extract_injected_require.rs");
include!("extract_loader_exports.rs");
include!("extract_created_require_cjs.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "tests/binding_and_hoist_coverage.rs"]
mod binding_and_hoist_coverage;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "tests/collector_scope_coverage.rs"]
mod collector_scope_coverage;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod coverage_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod extra_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod extract_bounded_math_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod import_metadata_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

#[cfg(all(test, feature = "test-instrumentation"))]
#[path = "ordinary_demand_tests.rs"]
mod ordinary_demand_tests;
#[cfg(all(test, feature = "test-instrumentation"))]
#[path = "extract_statement_legacy_tests.rs"]
mod statement_legacy;
#[cfg(all(test, feature = "test-instrumentation"))]
#[path = "extract_statement_mode.rs"]
mod statement_mode;
