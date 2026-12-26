use super::super::super::{helpers::sentinel, EmbeddedSqlKind};
use super::super::imported::constants::note_fragment_const;
use super::super::transaction;
use super::compose::{classify_init, contains_parameter_helper, expression_source_positions};
use super::{for_each_bound_name, BindingState, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{
    BindingPattern, Expression, VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_span::GetSpan;

mod bindings;
mod hoist;
mod namespace;
pub(super) use bindings::invalidate_vars;
use bindings::{clear_binding, var_scope};
pub(in crate::embedded::walk) use hoist::hoist_vars;
pub use hoist::hoisted_names;
pub(in crate::embedded::walk) use namespace::bind_query_property;

pub(in crate::embedded::walk) fn initialize_vars(
    declaration: &VariableDeclaration<'_>,
    visitor: &mut ScopeVisitor<'_>,
) {
    if declaration.kind == VariableDeclarationKind::Var {
        for declarator in &declaration.declarations {
            record_declarator(declarator, false, true, visitor);
        }
    }
}

pub(super) fn record_declarator(
    declarator: &VariableDeclarator<'_>,
    is_const: bool,
    is_var: bool,
    visitor: &mut ScopeVisitor<'_>,
) {
    let BindingPattern::BindingIdentifier(ident) = &declarator.id else {
        // Destructuring has no single SQL init to classify; bind every name
        // as a shadow so a nested `const { tag } = …` cannot keep a trusted
        // imported tag alias.
        if is_var {
            invalidate_vars(&declarator.id, visitor);
        } else {
            visitor.bind_param(&declarator.id, false);
            if let (BindingPattern::ObjectPattern(pattern), Some(init)) =
                (&declarator.id, &declarator.init)
            {
                super::super::imported::args::holders::note_destructured(visitor, pattern, init);
            }
        }
        return;
    };
    let Some(init) = &declarator.init else {
        if !is_var {
            visitor.bind_self_name(ident.name.as_str());
        }
        return;
    };
    let line = byte_offset_to_line(visitor.source, ident.span.start as usize);
    let (sql, kind) = classify_init(init, is_const, visitor);
    // The helper returns its input builder. A stored result still aliases the
    // caller's binding, which may be appended later before execution.
    let kind = if contains_parameter_helper(init, visitor) {
        EmbeddedSqlKind::Dynamic
    } else {
        kind
    };
    let sql_source_positions = if visitor.head_calls_only {
        Vec::new()
    } else {
        expression_source_positions(
            init,
            visitor,
            ident.span.start as usize,
            line,
            sql.as_deref(),
        )
    };
    let builder_identity = visitor.builder_identity_for_init(init);
    let namespace_executor = is_const && visitor.namespace_expression(init);
    let relative_executor_proof = visitor
        .relative_declaration_proof(ident.name.as_str(), declarator.id.span().start)
        .or_else(|| {
            is_const
                .then(|| visitor.relative_executor_proof(init))
                .flatten()
        });
    let condition_key = is_const.then(|| visitor.declaration_choice_key(init, ident.span.start));
    let value_identity = (is_const || visitor.scoped.parameters.tracks_identity(ident.span.start))
        .then(|| transaction::source_identity(ident.span.start))
        .flatten();
    if let Some(identity) = value_identity {
        if let Some(literal) = transaction::literal_identity(init) {
            visitor.scalar_literals.insert(identity, literal);
        }
    }
    let is_exec = visitor
        .scoped
        .contains_declaration(ident.name.as_str(), declarator.id.span().start);
    let executor_alias = is_exec
        .then_some(true)
        .or_else(|| relative_executor_proof.map(|_| false))
        .or(is_const.then_some(false));
    let scope_index = if is_var {
        var_scope(visitor, ident.name.as_str())
    } else {
        visitor.scopes.len().saturating_sub(1)
    };
    let init_sql = sql.clone();
    if let Some(scope) = visitor.scopes.get_mut(scope_index) {
        if is_var
            && scope
                .get(ident.name.as_str())
                .is_some_and(|binding| binding.initialized)
        {
            // Conflicting initializer sites do not identify one statement.
            let binding = scope.get_mut(ident.name.as_str()).unwrap();
            clear_binding(binding);
            visitor.clear_builder_fragment(scope_index, ident.name.as_str());
            return;
        }
        scope.insert(
            ident.name.to_string(),
            BindingState {
                value_identity,
                executor_alias,
                builder_identity,
                builder_effect_revision: 0,
                condition_key,
                variants: None,
                variants_limit: false,
                // A bare imported call is not yet known to be SQL, so it must not
                // make `value.append(...)` look like a builder mutation.
                sql_builder: sql.as_deref().is_some_and(|t| !sentinel::is_bare(t))
                    && matches!(
                        kind,
                        EmbeddedSqlKind::ImmutableLocal | EmbeddedSqlKind::Composed
                    ),
                sql,
                kind,
                line,
                initialized: true,
                sql_source_positions,
            },
        );
    }
    let init_name = ident.name.as_str();
    visitor.note_builder_init(scope_index, init_name, init, init_sql.as_deref(), line);
    if let Some(index) = relative_executor_proof {
        visitor.relative_proofs[scope_index].insert(init_name.to_string(), index);
    }
    if namespace_executor {
        visitor.namespace_proofs[scope_index].insert(init_name.to_string());
    }
    if is_const
        || matches!(
            unwrap_ts_wrappers(init),
            Expression::StringLiteral(_) | Expression::TemplateLiteral(_)
        )
    {
        visitor.note_text_start(scope_index, init_name, init);
    }
    if is_const {
        let ann = declarator.type_annotation.as_deref();
        visitor.note_const_object(ann, init, scope_index, init_name);
        // `list.map(pure).join('sep')` over a closed array is a closed string.
        let joined = matches!(
            unwrap_ts_wrappers(init),
            Expression::CallExpression(call) if visitor.closed_join(call).is_some()
        );
        visitor.note_text_const(init, scope_index, init_name, joined);
        note_fragment_const(visitor, init, scope_index, init_name);
        let probe_holder = super::super::imported::args::holders::const_holder(visitor, init);
        if let Some(holder) = probe_holder {
            visitor
                .literal_objects
                .note_holder(scope_index, init_name, holder);
        }
    } else if !is_var {
        // A `let` starts from its initializer; each later assignment merges
        // into the record, so a conditional reassignment of another import
        // cannot bind in silence either.
        let probe_holder = super::super::imported::args::holders::const_holder(visitor, init);
        if let Some(holder) = probe_holder {
            visitor
                .literal_objects
                .note_holder(scope_index, init_name, holder);
        }
    }
}
