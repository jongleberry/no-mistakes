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
}

impl FragmentUses {
    pub(in crate::embedded::walk) fn finish(mut self) -> FxHashSet<String> {
        self.candidates.retain(|name| !self.escapes.contains(name));
        self.candidates
    }
}

impl ScopeVisitor<'_> {
    fn template_strings(&self, template: &TaggedTemplateExpression<'_>) -> bool {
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

    pub(in crate::embedded::walk) fn note_fragment_append(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        if call.optional || member.optional || member.property.name != "append" {
            return;
        }
        let (Expression::TaggedTemplateExpression(tag), [arg]) =
            (&member.object, call.arguments.as_slice())
        else {
            return;
        };
        if let Some(Expression::Identifier(id)) = arg.as_expression() {
            let name = id.name.as_str();
            if self.imported_names.contains(name)
                && !self.shadowed_locally(name)
                && self.template_strings(tag)
            {
                self.fragment_uses.reads.insert(id.span.start);
                self.fragment_uses.candidates.insert(name.to_owned());
            }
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
