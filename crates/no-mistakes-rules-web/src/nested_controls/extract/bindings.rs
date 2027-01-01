//! Which symbol each name means, and which of them holds `children`.

use no_mistakes_core::fx::FxHashSet;
use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Expression, FormalParameters, IdentifierReference, Statement,
};
use oxc_semantic::{Scoping, SymbolId};
use oxc_span::GetSpan;

#[derive(Clone, Copy)]
pub(super) enum Body<'s, 'a> {
    Block(&'s oxc_ast::ast::FunctionBody<'a>),
    Expression(&'s Expression<'a>),
    Missing,
}

/// The symbol a reference means; a global or unknown name has none.
pub(super) fn symbol(scoping: &Scoping, reference: &IdentifierReference<'_>) -> Option<SymbolId> {
    scoping.get_reference(reference.reference_id()).symbol_id()
}

/// Whether a reference reads a value, not a type.
pub(super) fn reads_value(scoping: &Scoping, reference: &IdentifierReference<'_>) -> bool {
    !scoping.get_reference(reference.reference_id()).is_type()
}

/// A module-level binding that is never assigned, so it means its declaration.
pub(super) fn module_symbol(
    scoping: &Scoping,
    reference: &IdentifierReference<'_>,
) -> Option<SymbolId> {
    symbol(scoping, reference).filter(|found| {
        scoping.symbol_scope_id(*found) == scoping.root_scope_id()
            && !scoping.symbol_is_mutated(*found)
    })
}

/// The bindings through which one component reads its `children`.
#[derive(Default)]
pub(super) struct OwnChildren<'p, 'a> {
    pub(super) children: Option<SymbolId>,
    pub(super) props: Option<SymbolId>,
    /// Objects that still carry `children` when spread onto an element.
    pub(super) carriers: FxHashSet<SymbolId>,
    /// Default expression from `{ children = <expr> }`, with its byte offset.
    pub(super) default_children: Option<(&'p Expression<'a>, u32)>,
}

fn binding_ident_and_default<'p, 'a>(
    pattern: &'p BindingPattern<'a>,
) -> Option<(&'p BindingIdentifier<'a>, Option<&'p Expression<'a>>)> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => Some((id, None)),
        BindingPattern::AssignmentPattern(assign) => match &assign.left {
            BindingPattern::BindingIdentifier(id) => Some((id, Some(&assign.right))),
            _ => None,
        },
        _ => None,
    }
}

impl<'p, 'a> OwnChildren<'p, 'a> {
    pub(super) fn of(
        params: &'p FormalParameters<'a>,
        body: Body<'p, 'a>,
        scoping: &Scoping,
    ) -> Self {
        let mut own = Self::default();
        let Some(first) = params.items.first() else {
            return own;
        };
        let pattern = match &first.pattern {
            BindingPattern::AssignmentPattern(assign) => &assign.left,
            other => other,
        };
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                own.props = stable(id, scoping);
                own.carriers.extend(own.props);
                if let Body::Block(block) = body {
                    for statement in &block.statements {
                        own.destructured(statement, scoping);
                    }
                }
            }
            pattern => own.pattern(pattern, scoping),
        }
        own
    }

    /// `const { children, ...rest } = props;`
    fn destructured(&mut self, statement: &'p Statement<'a>, scoping: &Scoping) {
        let Statement::VariableDeclaration(declaration) = statement else {
            return;
        };
        for declarator in &declaration.declarations {
            if let Some(Expression::Identifier(init)) = &declarator.init {
                if self.props.is_some() && symbol(scoping, init) == self.props {
                    self.pattern(&declarator.id, scoping);
                }
            }
        }
    }

    fn pattern(&mut self, pattern: &'p BindingPattern<'a>, scoping: &Scoping) {
        let BindingPattern::ObjectPattern(object) = pattern else {
            return;
        };
        let mut takes_children = false;
        for property in &object.properties {
            if property.key.as_expression().is_some()
                || no_mistakes_core::ast::property_key_name(&property.key).as_deref()
                    != Some("children")
            {
                continue;
            }
            takes_children = true;
            if let Some((id, default)) = binding_ident_and_default(&property.value) {
                self.children = stable(id, scoping);
                if let Some(default_expr) = default {
                    self.default_children = Some((default_expr, default_expr.span().start));
                }
            }
        }
        if let Some(rest) = &object.rest {
            if let BindingPattern::BindingIdentifier(id) = &rest.argument {
                if !takes_children {
                    self.carriers.extend(stable(id, scoping));
                }
            }
        }
    }

    /// Whether this destructuring of `props` leaves `children` accounted for.
    pub(super) fn keeps_track(&self, pattern: &BindingPattern<'_>) -> bool {
        let BindingPattern::ObjectPattern(object) = pattern else {
            return false;
        };
        let mut takes_children = false;
        for property in &object.properties {
            if property.key.as_expression().is_some()
                || no_mistakes_core::ast::property_key_name(&property.key).as_deref()
                    != Some("children")
            {
                continue;
            }
            takes_children = true;
            let Some((id, _)) = binding_ident_and_default(&property.value) else {
                return false;
            };
            if self.children != Some(id.symbol_id()) {
                return false;
            }
        }
        match object.rest.as_deref().map(|rest| &rest.argument) {
            None => true,
            Some(BindingPattern::BindingIdentifier(id)) => {
                takes_children || self.carriers.contains(&id.symbol_id())
            }
            Some(_) => false,
        }
    }

    pub(super) fn is_children(&self, expression: &Expression<'_>, scoping: &Scoping) -> bool {
        match expression {
            Expression::Identifier(id) => {
                self.children.is_some() && symbol(scoping, id) == self.children
            }
            Expression::StaticMemberExpression(member) => {
                member.property.name == "children"
                    && matches!(&member.object, Expression::Identifier(object)
                        if symbol(scoping, object).is_some_and(|found| self.carriers.contains(&found)))
            }
            _ => false,
        }
    }

    pub(super) fn carries_children(&self, expression: &Expression<'_>, scoping: &Scoping) -> bool {
        matches!(expression, Expression::Identifier(id)
            if symbol(scoping, id).is_some_and(|found| self.carriers.contains(&found)))
    }
}

fn stable(id: &BindingIdentifier<'_>, scoping: &Scoping) -> Option<SymbolId> {
    Some(id.symbol_id()).filter(|found| !scoping.symbol_is_mutated(*found))
}
