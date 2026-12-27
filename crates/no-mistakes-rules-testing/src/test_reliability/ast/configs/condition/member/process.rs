use super::super::super::super::Collector;
use super::super::super::changes::{call_arg_position, is_readonly_condition_parent};
use super::super::super::member_path::{is_transparent_wrapper, MemberPath};
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::GetSpan;
use oxc_syntax::operator::UnaryOperator;

const GLOBAL_PROCESS_ROOTS: [&str; 4] = ["globalThis", "global", "self", "window"];

fn is_process_module(specifier: &str) -> bool {
    matches!(specifier, "process" | "node:process")
}

impl Collector<'_, '_> {
    pub(super) fn has_process_write(&self) -> bool {
        *self.read_constants.process_mutated.get_or_init(|| {
            self.bindings
                .other_imports()
                .values()
                .any(|imp| is_process_module(imp.specifier.as_ref()))
                || self.any_unresolved("process", |id| self.is_env_root_mutated(id))
                || GLOBAL_PROCESS_ROOTS
                    .into_iter()
                    .any(|name| self.any_unresolved(name, |id| self.touches_global_process(id)))
                || self.any_unresolved("require", |id| self.is_process_require(id))
        })
    }

    fn any_unresolved(&self, name: &str, mut check: impl FnMut(NodeId) -> bool) -> bool {
        let scope = self.bindings.semantic.scoping();
        scope
            .root_unresolved_references()
            .get(name)
            .is_some_and(|refs| {
                refs.iter()
                    .any(|&ref_id| check(scope.get_reference(ref_id).node_id()))
            })
    }

    fn touches_global_process(&self, node_id: NodeId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(node_id).span();
        let mut path = MemberPath::new();
        for parent in nodes.ancestor_kinds(node_id) {
            if is_transparent_wrapper(parent) || path.step(parent, span) {
                span = parent.span();
                continue;
            }
            return !(path.has_member() && path.first_property().is_some_and(|p| p != "process"));
        }
        true
    }

    fn is_process_require(&self, node_id: NodeId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(node_id).span();
        for parent in nodes.ancestor_kinds(node_id) {
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            let AstKind::CallExpression(call) = parent else {
                return false;
            };
            if call.callee.span() != span {
                return false;
            }
            return call
                .arguments
                .first()
                .and_then(|arg| arg.as_expression())
                .map(unwrap_ts_wrappers)
                .is_some_and(|expr| match expr {
                    Expression::StringLiteral(lit) => is_process_module(&js_literal(lit)),
                    _ => false,
                });
        }
        false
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
