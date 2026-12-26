//! The recording of what a declared variable holds for a helper call.

use super::holders::const_holder;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, VariableDeclarator};

/// What the declared variable holds, and when it copies another variable the
/// alias of the two names: one object behind both, so a mutation through
/// either must reach the records of them all.
pub(in crate::embedded::walk) fn note_var_holder(
    visitor: &mut ScopeVisitor<'_>,
    init: &Expression<'_>,
    scope_index: usize,
    name: &str,
) {
    // An initializer whose own evaluation reassigns something it reads makes
    // the capture a lie in both directions: a property read after the write
    // is not the value the pre-walk classification saw, and one read before
    // it may hide a fragment the write introduces. What it holds is unproven.
    let writey = super::pattern_writes::contains_mutation(init, visitor);
    let holder = match (writey, const_holder(visitor, init)) {
        (true, _)
            if matches!(
                unwrap_ts_wrappers(init),
                Expression::ObjectExpression(_) | Expression::ArrayExpression(_)
            ) =>
        {
            crate::embedded::walk::const_literals::Holder::Unreadable
        }
        (true, Some(_)) => crate::embedded::walk::const_literals::Holder::Unreadable,
        (_, Some(holder)) => holder,
        (_, None) => return,
    };
    if let Expression::Identifier(source) = unwrap_ts_wrappers(init) {
        // Copying is a read, not a mutation: the reference must not poison
        // what the source holds, or every copy would die in its own
        // declaration — and through the alias, take the copy with it.
        visitor.literal_objects.read_spans.push(source.span.start);
        // An imported name is not a variable here: poisoning it is noise, and
        // cascading the noise into the local copy would kill what it holds.
        if !visitor.imported_names.contains(source.name.as_str()) {
            visitor
                .literal_objects
                .holder_aliases
                .push((name.to_string(), source.name.to_string()));
        }
    }
    // A container stores the one object behind each bare identifier in it,
    // so the container and every such source share what a mutation through
    // either reaches — the same aliasing a whole-identifier copy gets.
    let mut shared = |source: &oxc_ast::ast::IdentifierReference<'_>| {
        if !visitor.imported_names.contains(source.name.as_str())
            && visitor
                .literal_objects
                .holder(&visitor.scopes, source.name.as_str())
                .is_some()
        {
            // Storing the object in the container is the same kind of read
            // copying it is: the alias edge is what tracks the sharing, so
            // the reference itself must not poison what the source holds.
            visitor.literal_objects.read_spans.push(source.span.start);
            visitor
                .literal_objects
                .holder_aliases
                .push((name.to_string(), source.name.to_string()));
        }
    };
    for_each_shared_source(init, &mut shared);
    visitor
        .literal_objects
        .note_holder(scope_index, name, holder);
}

/// The holder capture at the declarator's actual visit. Lexical declarations
/// are pre-scanned for their names, but what they hold is only known once the
/// statements before them have run: a copy or destructuring of a variable
/// mutated since its own declaration must already read it as unreadable.
pub(in crate::embedded::walk) fn note_visited_holder(
    visitor: &mut ScopeVisitor<'_>,
    declarator: &VariableDeclarator<'_>,
) {
    if visitor.declaring_var {
        // Var rebinds like let — but what the binding holds is published
        // only once the initializer has walked, in finish_var_holder: the
        // initializer runs before the replacement, so a query inside it
        // reads what the binding held before, exactly as merge_assigned
        // runs after the right side of an assignment.
        crate::embedded::walk::resolve::for_each_bound_name(&declarator.id, &mut |name| {
            visitor
                .literal_objects
                .mutable_holders
                .insert(name.to_string());
        });
        return;
    }
    // Rebindable regardless of what the initializer is, or whether there is
    // one: a replacement before the invocation is invisible at the capture.
    if !visitor.declaring_const {
        crate::embedded::walk::resolve::for_each_bound_name(&declarator.id, &mut |name| {
            visitor
                .literal_objects
                .mutable_holders
                .insert(name.to_string());
        });
    }
    let scope_index = visitor.scopes.len() - 1;
    if let (BindingPattern::ObjectPattern(pattern), Some(init)) = (&declarator.id, &declarator.init)
    {
        super::destructured::note_destructured(visitor, pattern, init, false);
        return;
    }
    let (BindingPattern::BindingIdentifier(ident), Some(init)) = (&declarator.id, &declarator.init)
    else {
        return;
    };
    note_var_holder(visitor, init, scope_index, ident.name.as_str());
}

/// The var half of the declaration visit, after the initializer has
/// walked: a var initializer executes as an assignment where it stands, a
/// repeated declaration's included, so it merges into whatever the binding
/// already holds exactly as one — and no earlier, or a query inside the
/// initializer would read the replacement instead of the value it replaces.
pub(in crate::embedded::walk) fn finish_var_holder(
    visitor: &mut ScopeVisitor<'_>,
    declarator: &VariableDeclarator<'_>,
) {
    if !visitor.declaring_var {
        return;
    }
    if let BindingPattern::BindingIdentifier(ident) = &declarator.id {
        if let Some(init) = &declarator.init {
            super::holders::merge_assigned(
                visitor,
                ident.name.as_str(),
                init,
                oxc_ast::ast::AssignmentOperator::Assign,
            );
        }
        return;
    }
    super::var_pattern::note_var_pattern(visitor, declarator);
}

/// Every bare identifier whose object the initializer shares by reference:
/// a container stores the one object behind each identifier in it, and a
/// conditional or logical initializer that selects a holder is that object
/// exactly as a direct copy is — the same aliasing a whole-identifier copy
/// gets, at any nesting depth inside them.
pub(super) fn for_each_shared_source<'e>(
    expression: &'e Expression<'e>,
    on_source: &mut impl FnMut(&'e oxc_ast::ast::IdentifierReference<'e>),
) {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(source) => on_source(source),
        Expression::ObjectExpression(object) => {
            for property in &object.properties {
                match property {
                    oxc_ast::ast::ObjectPropertyKind::ObjectProperty(property) => {
                        for_each_shared_source(&property.value, on_source);
                    }
                    oxc_ast::ast::ObjectPropertyKind::SpreadProperty(spread) => {
                        for_each_shared_source(&spread.argument, on_source);
                    }
                    oxc_ast::ast::ObjectPropertyKind::MethodProperty(_) => {}
                }
            }
        }
        Expression::ArrayExpression(array) => {
            for element in &array.elements {
                use oxc_ast::ast::ArrayExpressionElement as Element;
                match element {
                    Element::SpreadElement(spread) => {
                        for_each_shared_source(&spread.argument, on_source);
                    }
                    _ => {
                        if let Some(element) = element.as_expression() {
                            for_each_shared_source(element, on_source);
                        }
                    }
                }
            }
        }
        Expression::ConditionalExpression(conditional) => {
            for_each_shared_source(&conditional.consequent, on_source);
            for_each_shared_source(&conditional.alternate, on_source);
        }
        Expression::LogicalExpression(logical) => {
            for_each_shared_source(&logical.left, on_source);
            for_each_shared_source(&logical.right, on_source);
        }
        _ => {}
    }
}
