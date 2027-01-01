//! The queue name argument of a class field's value.
//!
//! Fields are bound after the walk, when the file-wide string constants hold
//! whichever same-named constant came last. So a name is read in the scope of
//! the argument itself, and anything that is not known there stays unknown.
use super::QueueVisitor;
use crate::class_fields::FIELD_ID;
use crate::extract_helpers::static_string;
use oxc_ast::ast::{Argument, Expression};

const MAX_ALIASES: u8 = 8;

type QueueName = (Option<String>, Option<String>);

impl QueueVisitor<'_> {
    /// The name, or the import that holds it, for the queue that
    /// `declaration` declares.
    pub(crate) fn declared_queue_name(
        &mut self,
        arg: &Argument<'_>,
        declaration: u32,
    ) -> QueueName {
        if declaration & FIELD_ID == 0 {
            return self.resolve_queue_name_arg(arg);
        }
        match arg.as_expression().map(Expression::get_inner_expression) {
            Some(Expression::Identifier(id)) => {
                self.lexical_name(id.name.as_str(), id.span.start, 0)
            }
            Some(Expression::StaticMemberExpression(member)) => {
                if let Expression::Identifier(object) = member.object.get_inner_expression() {
                    let (name, at) = (object.name.as_str(), object.span.start);
                    // A local value hides a namespace import of the same name.
                    if self.lexical_binding(name, at).is_some()
                        && (member.property.name != "name" || self.local_queue(name, at).is_none())
                    {
                        return (None, None);
                    }
                }
                self.resolve_queue_name_arg(arg)
            }
            Some(expr) => (static_string(expr), None),
            None => (None, None),
        }
    }

    pub(crate) fn lexical_name(&self, name: &str, at: u32, depth: u8) -> QueueName {
        let Some(binding) = self.lexical_binding(name, at) else {
            let imported = self.facts.string_imports.contains_key(name);
            return (None, imported.then(|| name.to_string()));
        };
        // Only a `const` keeps its value: a parameter or `let` has none here.
        match binding.init.map(Expression::get_inner_expression) {
            Some(Expression::Identifier(id)) if depth < MAX_ALIASES => {
                self.lexical_name(id.name.as_str(), id.span.start, depth + 1)
            }
            Some(value) => (static_string(value), None),
            None => (None, None),
        }
    }
}
