//! A tagged literal creates a mutable object. Only a read as the argument
//! to a fresh statement's append copies its text without exposing the object.
use super::super::{resolve::compose::tag_shadowed, ScopeVisitor};
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Declaration, Expression, IdentifierReference, Program,
    Statement, TaggedTemplateExpression, VariableDeclarationKind,
};

#[derive(Default)]
pub(in crate::embedded::walk) struct FragmentUses {
    candidates: FxHashSet<String>,
    reads: FxHashSet<u32>,
    escapes: FxHashSet<String>,
    fresh_receivers: FxHashSet<u32>,
}

impl FragmentUses {
    pub(in crate::embedded::walk) fn finish(mut self) -> FxHashSet<String> {
        self.candidates.retain(|name| !self.escapes.contains(name));
        self.candidates
    }
}

impl ScopeVisitor<'_> {
    pub(super) fn template_strings(&self, template: &TaggedTemplateExpression<'_>) -> bool {
        matches!(&template.tag, Expression::Identifier(id)
            if self.functions.imported_sql_tags().parameterizes_all(&template.tag)
                && !tag_shadowed(id.name.as_str(), self))
    }

    pub(in crate::embedded::walk) fn note_static_exports(&mut self, program: &Program<'_>) {
        for statement in &program.body {
            let Statement::ExportDeclaration(export) = statement else {
                continue;
            };
            let Declaration::VariableDeclaration(decl) = &export.declaration else {
                continue;
            };
            if decl.kind != VariableDeclarationKind::Const {
                continue;
            }
            for item in &decl.declarations {
                if let (
                    BindingPattern::BindingIdentifier(id),
                    Some(Expression::TaggedTemplateExpression(tag)),
                ) = (&item.id, &item.init)
                {
                    if tag.quasi.expressions.is_empty() && self.template_strings(tag) {
                        self.fragment_uses.candidates.insert(id.name.to_string());
                    }
                }
            }
        }
    }

    // Until the first intervening statement or effectful argument, a new
    // const builder cannot have escaped or had its append method replaced.
    pub(in crate::embedded::walk) fn note_adjacent_append<'a>(
        &mut self,
        statement: &'a Statement<'_>,
        fresh: Option<&'a str>,
    ) -> Option<&'a str> {
        if let (Some(name), Statement::ExpressionStatement(stmt)) = (fresh, statement) {
            let mut receiver = &stmt.expression;
            let mut simple = true;
            while let Expression::CallExpression(link) = receiver {
                let (base, arg) = append(link)?;
                simple &= self.simple_copy(arg);
                receiver = base;
            }
            if let Expression::Identifier(id) = receiver {
                if id.name.as_str() == name
                    && matches!(stmt.expression, Expression::CallExpression(_))
                {
                    // Each read checks its own preceding links. An unknown
                    // suffix only invalidates the receiver for later reads.
                    self.fragment_uses.fresh_receivers.insert(id.span.start);
                    return simple.then_some(name);
                }
            }
        }
        let Statement::VariableDeclaration(decl) = statement else {
            return None;
        };
        let [item] = decl.declarations.as_slice() else {
            return None;
        };
        let (
            BindingPattern::BindingIdentifier(id),
            Some(Expression::TaggedTemplateExpression(tag)),
        ) = (&item.id, &item.init)
        else {
            return None;
        };
        (decl.kind == VariableDeclarationKind::Const && self.template_strings(tag))
            .then_some(id.name.as_str())
    }

    /// The declaration and these consecutive calls share a statement list.
    /// Even in a branch, every execution of this fresh builder runs them.
    pub(in crate::embedded::walk) fn adjacent_append(&self, call: &CallExpression<'_>) -> bool {
        self.fragment_uses
            .fresh_receivers
            .contains(&call.span.start)
    }

    fn simple_copy(&self, arg: &Expression<'_>) -> bool {
        match arg {
            Expression::StringLiteral(_) => true,
            Expression::Identifier(id) => {
                self.imported_names.contains(id.name.as_str())
                    && !self.shadowed_locally(id.name.as_str())
            }
            Expression::TaggedTemplateExpression(tag) => {
                tag.quasi.expressions.is_empty() && self.template_strings(tag)
            }
            _ => false,
        }
    }

    pub(in crate::embedded::walk) fn note_fragment_append(&mut self, call: &CallExpression<'_>) {
        let Some((mut receiver, Expression::Identifier(id))) = append(call) else {
            return;
        };
        let name = id.name.as_str();
        // An export can be copied in its own module as well as by importers.
        if self.shadowed_locally(name)
            || !(self.imported_names.contains(name) || self.fragment_uses.candidates.contains(name))
        {
            return;
        }
        // Direct fluent calls return the same fresh statement. Never follow
        // an optional call, arbitrary method, or a builder alias.
        while let Expression::CallExpression(link) = receiver {
            let Some((base, arg)) = append(link) else {
                return;
            };
            if !self.simple_copy(arg) {
                return;
            }
            receiver = base;
        }
        let fresh = match receiver {
            Expression::TaggedTemplateExpression(tag) => self.template_strings(tag),
            Expression::Identifier(base) => self
                .fragment_uses
                .fresh_receivers
                .contains(&base.span.start),
            _ => false,
        };
        if fresh {
            self.fragment_uses.reads.insert(id.span.start);
            self.fragment_uses.candidates.insert(name.to_owned());
        }
    }

    pub(in crate::embedded::walk) fn note_fragment_reference(
        &mut self,
        id: &IdentifierReference<'_>,
    ) {
        let name = id.name.as_str();
        // Record even an escape that precedes the first append. A shadow
        // sharing the spelling can only disqualify a candidate.
        if (self.fragment_uses.candidates.contains(name) || self.imported_names.contains(name))
            && !self.fragment_uses.reads.contains(&id.span.start)
        {
            self.fragment_uses.escapes.insert(name.to_owned());
        }
    }
}

pub(super) fn append<'e, 'a>(
    call: &'e CallExpression<'a>,
) -> Option<(&'e Expression<'a>, &'e Expression<'a>)> {
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    let [arg] = call.arguments.as_slice() else {
        return None;
    };
    if call.optional || member.optional || member.property.name != "append" {
        return None;
    }
    Some((&member.object, arg.as_expression()?))
}
