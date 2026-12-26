//! Whether a builder can still be only what its declaration wrote.
use super::receivers::appended_to;
use crate::template_relations::tags::Bindings;
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use std::collections::HashSet;

impl Bindings<'_, '_> {
    /// Every use of the binding copies its text: an interpolation, or an
    /// argument of `.append`. A receiver, an alias, another call's argument or
    /// an export can reach code that adds to it.
    pub(super) fn only_copied(&self, symbol: SymbolId) -> bool {
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let nodes = self.semantic.nodes();
        let statement = nodes.parent_id(nodes.parent_id(declaration));
        !matches!(nodes.kind(statement), AstKind::ExportDeclaration(_))
            && (self.semantic.scoping().get_resolved_references(symbol))
                .all(|reference| self.copies(reference.node_id()))
    }

    /// Every use of a local builder stays inside this file's template
    /// interpolations, `.append(...)` receiver/argument positions, or the SQL
    /// argument of a confirmed executor call.
    pub(super) fn not_handed_out(
        &self,
        symbol: SymbolId,
        executor_call_starts: &HashSet<u32>,
    ) -> bool {
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let nodes = self.semantic.nodes();
        let statement = nodes.parent_id(nodes.parent_id(declaration));
        !matches!(nodes.kind(statement), AstKind::ExportDeclaration(_))
            && (self.semantic.scoping().get_resolved_references(symbol))
                .all(|reference| self.local_builder_use(reference.node_id(), executor_call_starts))
    }

    fn copies(&self, mut node: NodeId) -> bool {
        let nodes = self.semantic.nodes();
        loop {
            let parent = nodes.parent_id(node);
            match nodes.kind(parent) {
                AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::TSTypeAssertion(_)
                | AstKind::ConditionalExpression(_)
                | AstKind::LogicalExpression(_) => node = parent,
                AstKind::TemplateLiteral(_) => return true,
                AstKind::CallExpression(call) => {
                    return appended_to(call).is_some()
                        && call.callee.span() != nodes.kind(node).span();
                }
                _ => return false,
            }
        }
    }

    fn local_builder_use(&self, mut node: NodeId, executor_call_starts: &HashSet<u32>) -> bool {
        let nodes = self.semantic.nodes();
        loop {
            let parent = nodes.parent_id(node);
            match nodes.kind(parent) {
                AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::TSTypeAssertion(_)
                | AstKind::ConditionalExpression(_)
                | AstKind::LogicalExpression(_) => node = parent,
                AstKind::TemplateLiteral(_) => return true,
                AstKind::StaticMemberExpression(_) | AstKind::ComputedMemberExpression(_) => {
                    let AstKind::CallExpression(call) = nodes.parent_kind(parent) else {
                        return false;
                    };
                    return appended_to(call)
                        .is_some_and(|receiver| receiver.span() == nodes.kind(node).span());
                }
                AstKind::CallExpression(call) => {
                    let node_span = nodes.kind(node).span();
                    return (appended_to(call).is_some() && call.callee.span() != node_span)
                        || (executor_call_starts.contains(&call.span.start)
                            && call
                                .arguments
                                .first()
                                .is_some_and(|arg| arg.span() == node_span));
                }
                _ => return false,
            }
        }
    }
}
