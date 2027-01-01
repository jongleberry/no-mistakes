pub(super) mod exact_origins;
pub(super) mod executor;
pub(super) use executor::{argument_call, executor_call, executor_call_at};
mod builder_text;
pub(super) mod provisional;
pub(super) use provisional::{push_confirmed, push_confirmed_at, record_executor_call};
pub(super) mod append;
mod chain;
pub(super) mod compose;
pub mod functions;
mod loops;
pub mod vars;
pub(super) use vars::{bind_query_property, hoist_vars, hoisted_names, initialize_vars};

pub(crate) use super::variants::origins::rewrite as rewrite_origins;
pub(super) use append::{apply_append, apply_append_to, apply_hole_append};
pub(in crate::embedded::walk) use compose::{
    appended_builder_fragment, builder_fragment, is_builder_append,
};
pub(super) use functions::LocalFunctions;
pub(super) use loops::{bind_for_statement_left, enter_classic_for, leave_classic_for};

use super::super::EmbeddedSqlKind;
use super::{BindingState, ScopeVisitor};
pub(super) use compose::classify_init;
use oxc_ast::ast::{BindingPattern, Declaration, Function, Statement, VariableDeclaration};

/// Every name a parameter or declarator's binding pattern introduces,
/// however deeply destructured — `x`, `{ a: x }`, `[x]`, `{ x = 1 }`, and any
/// nesting or combination of those, plus rest elements. A shadow check that
/// only handled a bare `BindingIdentifier` would miss a destructured
/// parameter shadowing a same-named top-level helper (`function f({ safe })`
/// shadows a top-level `safe`), letting `resolve_chain`/`resolve_named`
/// wrongly resolve calls through it.
pub(super) fn for_each_bound_name<'a>(
    pattern: &BindingPattern<'a>,
    on_name: &mut impl FnMut(&'a str),
) {
    for_each_bound_identifier(pattern, &mut |ident| on_name(ident.name.as_str()));
}

pub(super) use no_mistakes_ts_facts::ast::for_each_bound_identifier;

pub(super) fn record_statements(statements: &[Statement<'_>], visitor: &mut ScopeVisitor<'_>) {
    visitor.record_namespace_types(statements);
    visitor.record_find_guards(statements);
    for statement in statements {
        visitor.record_parameter_types(statement);
        match statement {
            Statement::VariableDeclaration(declaration) => {
                record_variable_declaration(declaration, visitor);
            }
            Statement::FunctionDeclaration(function) => {
                record_function_declaration(function, visitor);
            }
            Statement::ClassDeclaration(class) => {
                record_nested_type_name(class.id.as_ref().map(|id| id.name.as_str()), visitor);
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(declaration) => {
                    record_variable_declaration(declaration, visitor);
                }
                Declaration::FunctionDeclaration(function) => {
                    record_function_declaration(function, visitor);
                }
                Declaration::ClassDeclaration(class) => {
                    record_nested_type_name(class.id.as_ref().map(|id| id.name.as_str()), visitor);
                }
                _ => {}
            },
            _ => {}
        }
    }
    visitor.seed_selecting_operands_in_statements(statements);
}

/// Binds a nested function declaration's own name into its enclosing scope,
/// as a shadow marker only — `LocalFunctions` never collects a nested
/// declaration's body (see its own doc comment), so this exists solely to
/// make `shadowed_locally` recognize that the name no longer refers to a
/// same-named top-level helper within this scope. A top-level declaration
/// is skipped: it lands in the program's own outermost scope, which
/// `shadowed_locally` always excludes, so recording it there would only
/// risk clobbering a same-named top-level `const` binding's own already
/// classified `BindingState` (JS forbids the collision within one real
/// scope, but the parser doesn't enforce that, and existing fixtures rely
/// on a same-named top-level helper never shadowing itself).
fn record_function_declaration(function: &Function<'_>, visitor: &mut ScopeVisitor<'_>) {
    if visitor.scopes.len() <= 1 {
        return;
    }
    let Some(id) = &function.id else { return };
    let line = no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
        visitor.source,
        id.span.start as usize,
    );
    if visitor.executor_options.track_transaction_helpers {
        let scope_index = visitor.scopes.len() - 1;
        visitor
            .inventory_fn_starts
            .insert((scope_index, id.name.to_string()), id.span.start);
    }
    if let Some(scope) = visitor.current_scope() {
        scope.insert(
            id.name.to_string(),
            BindingState {
                value_identity: None,
                executor_alias: None,
                builder_identity: None,
                builder_effect_revision: 0,
                condition_key: None,
                variants: None,
                variants_limit: false,
                sql: None,
                kind: EmbeddedSqlKind::Dynamic,
                line,
                initialized: false,
                sql_builder: false,
                sql_source_positions: Vec::new(),
            },
        );
    }
}

fn record_nested_type_name(name: Option<&str>, visitor: &mut ScopeVisitor<'_>) {
    if visitor.scopes.len() <= 1 {
        return;
    }
    if let Some(name) = name {
        visitor.bind_self_name(name);
    }
}

fn record_variable_declaration(
    declaration: &VariableDeclaration<'_>,
    visitor: &mut ScopeVisitor<'_>,
) {
    // Function-scoped declarations are initialized at their actual visit.
    if declaration.kind == oxc_ast::ast::VariableDeclarationKind::Var {
        return;
    }
    let is_const = visitor.is_const_declaration(declaration.kind);
    for declarator in &declaration.declarations {
        vars::record_declarator(declarator, is_const, false, visitor);
        visitor.bind_object_text(declarator, false);
        if is_const {
            visitor.bind_unread_chain(declarator);
        }
    }
}

impl ScopeVisitor<'_> {
    pub(super) fn is_const_declaration(&self, kind: oxc_ast::ast::VariableDeclarationKind) -> bool {
        let is_using = matches!(
            kind,
            oxc_ast::ast::VariableDeclarationKind::Using
                | oxc_ast::ast::VariableDeclarationKind::AwaitUsing
        );
        if is_using {
            if let Some(signals) = self.reuse_signals {
                signals.saw_using_decl.set(true);
            }
        }
        kind == oxc_ast::ast::VariableDeclarationKind::Const
            || (self.executor_options.track_transaction_helpers && is_using)
    }
}
