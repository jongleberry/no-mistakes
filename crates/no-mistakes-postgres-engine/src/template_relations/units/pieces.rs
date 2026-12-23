//! The literals a builder is composed from, by where they start.
use super::receivers::appended_to;
use crate::template_relations::tags::{Bindings, Trust};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::{ast, AstKind};
use oxc_semantic::SymbolId;
use std::collections::HashSet;

impl<'a> Bindings<'_, 'a> {
    /// Add every trusted template whose text `expression` may hold.
    pub(super) fn pieces(
        &self,
        expression: &'a ast::Expression<'a>,
        found: &mut HashSet<u32>,
        seen: &mut HashSet<SymbolId>,
    ) {
        use ast::Expression as E;
        match unwrap_ts_wrappers(expression) {
            E::TaggedTemplateExpression(tagged) if self.tag(&tagged.tag) == Trust::Trusted => {
                found.insert(tagged.quasi.span.start);
            }
            E::Identifier(name) => {
                let Some(symbol) = self.symbol(name) else {
                    return;
                };
                if !seen.insert(symbol) {
                    return;
                }
                let scoping = self.semantic.scoping();
                let declaration = scoping.symbol_declaration(symbol);
                if let AstKind::VariableDeclarator(declarator) =
                    self.semantic.nodes().kind(declaration)
                {
                    if let Some(init) = &declarator.init {
                        self.pieces(init, found, seen);
                    }
                }
                for write in scoping.get_resolved_references(symbol) {
                    if let AstKind::AssignmentExpression(assignment) =
                        self.semantic.nodes().parent_kind(write.node_id())
                    {
                        if write.is_write() {
                            self.pieces(&assignment.right, found, seen);
                        }
                    }
                }
            }
            E::ConditionalExpression(choice) => {
                self.pieces(&choice.consequent, found, seen);
                self.pieces(&choice.alternate, found, seen);
            }
            E::LogicalExpression(logical) => {
                self.pieces(&logical.left, found, seen);
                self.pieces(&logical.right, found, seen);
            }
            E::AssignmentExpression(assignment) => self.pieces(&assignment.right, found, seen),
            E::CallExpression(call) => {
                if let Some(receiver) = appended_to(call) {
                    self.pieces(receiver, found, seen);
                    for argument in &call.arguments {
                        if let Some(argument) = argument.as_expression() {
                            self.pieces(argument, found, seen);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
