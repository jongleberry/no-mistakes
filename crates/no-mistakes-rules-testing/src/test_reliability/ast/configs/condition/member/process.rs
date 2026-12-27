use super::super::super::super::Collector;
use super::super::super::changes::{call_arg_position, is_readonly_condition_parent};
use super::super::super::member_path::{is_transparent_wrapper, MemberPath};
use oxc_ast::ast::BindingPattern;
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::GetSpan;
use oxc_syntax::operator::UnaryOperator;

impl Collector<'_, '_> {
    pub(super) fn has_process_write(&self) -> bool {
        *self.read_constants.process_mutated.get_or_init(|| {
            let scope = self.bindings.semantic.scoping();
            let Some(refs) = scope.root_unresolved_references().get("process") else {
                return false;
            };
            refs.iter()
                .any(|&ref_id| self.is_env_root_mutated(scope.get_reference(ref_id).node_id()))
        })
    }

    pub(super) fn has_import_meta_write(&self) -> bool {
        *self
            .read_constants
            .fn_cache
            .import_meta_mutated
            .get_or_init(|| {
                let nodes = self.bindings.semantic.nodes();
                nodes.iter().any(|node| {
                    matches!(node.kind(), AstKind::ImportMeta(_))
                        && self.is_env_root_mutated(node.id())
                })
            })
    }

    fn is_env_root_mutated(&self, node_id: NodeId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(node_id).span();
        let mut path = MemberPath::new();
        for parent in nodes.ancestor_kinds(node_id) {
            if is_transparent_wrapper(parent) || path.step(parent, span) {
                span = parent.span();
                continue;
            }
            if path.has_member() && path.first_property().is_some_and(|p| p != "env") {
                return false;
            }
            if path.depth() <= 1 {
                return !match parent {
                    AstKind::VariableDeclarator(decl)
                        if decl.init.as_ref().is_some_and(|i| i.span() == span) =>
                    {
                        match &decl.id {
                            BindingPattern::ObjectPattern(_) if path.depth() == 1 => true,
                            BindingPattern::BindingIdentifier(_)
                            | BindingPattern::ObjectPattern(_) => !decl
                                .id
                                .get_binding_identifiers()
                                .into_iter()
                                .filter_map(|id| id.symbol_id.get())
                                .any(|sym| self.is_symbol_changed(sym)),
                            _ => false,
                        }
                    }
                    AstKind::CallExpression(call) => {
                        call_arg_position(&call.arguments, span).is_some()
                            && self.is_readonly_call(call, false)
                    }
                    AstKind::ExpressionStatement(_) => true,
                    _ => is_readonly_condition_parent(parent, span),
                };
            }
            return match parent {
                AstKind::AssignmentExpression(set) if set.left.span() == span => true,
                AstKind::AssignmentTargetPropertyProperty(p) if p.binding.span() == span => true,
                AstKind::AssignmentTargetWithDefault(d) if d.binding.span() == span => true,
                AstKind::AssignmentTargetRest(_)
                | AstKind::ArrayAssignmentTarget(_)
                | AstKind::ObjectAssignmentTarget(_) => true,
                AstKind::ForInStatement(s) if s.left.span() == span => true,
                AstKind::ForOfStatement(s) if s.left.span() == span => true,
                AstKind::UpdateExpression(_) => true,
                AstKind::UnaryExpression(u) => u.operator == UnaryOperator::Delete,
                AstKind::CallExpression(call) if self.mutates_first_arg(call, span) => true,
                _ => false,
            };
        }
        false
    }
}
