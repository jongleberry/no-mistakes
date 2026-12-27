use super::super::super::super::Collector;
use super::super::super::changes::call_arg_position;
use super::super::super::member_path::{is_transparent_wrapper, MemberPath};
use oxc_ast::ast::BindingPattern;
use oxc_ast::AstKind;
use oxc_span::GetSpan;
use oxc_syntax::operator::UnaryOperator;

impl Collector<'_, '_> {
    pub(super) fn has_process_write(&self) -> bool {
        *self.read_constants.process_mutated.get_or_init(|| {
            let scope = self.bindings.semantic.scoping();
            let nodes = self.bindings.semantic.nodes();
            let Some(refs) = scope.root_unresolved_references().get("process") else {
                return false;
            };
            refs.iter().any(|&ref_id| {
                let node_id = scope.get_reference(ref_id).node_id();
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
                    return match parent {
                        AstKind::AssignmentExpression(set) if set.left.span() == span => true,
                        AstKind::AssignmentExpression(assign)
                            if path.depth() <= 1 && assign.right.span() == span =>
                        {
                            true
                        }
                        AstKind::AssignmentTargetPropertyProperty(p)
                            if p.binding.span() == span =>
                        {
                            true
                        }
                        AstKind::AssignmentTargetWithDefault(d)
                            if d.binding.span() == span || path.depth() <= 1 =>
                        {
                            true
                        }
                        AstKind::AssignmentTargetRest(_)
                        | AstKind::ArrayAssignmentTarget(_)
                        | AstKind::ObjectAssignmentTarget(_) => true,
                        AstKind::ForInStatement(s) if s.left.span() == span => true,
                        AstKind::ForOfStatement(s) if s.left.span() == span => true,
                        AstKind::ObjectProperty(_)
                        | AstKind::ArrayExpression(_)
                        | AstKind::SpreadElement(_)
                        | AstKind::ReturnStatement(_)
                        | AstKind::ArrowFunctionExpression(_)
                            if path.depth() <= 1 =>
                        {
                            true
                        }
                        AstKind::UpdateExpression(_) => true,
                        AstKind::UnaryExpression(u) => u.operator == UnaryOperator::Delete,
                        AstKind::CallExpression(call) if self.mutates_first_arg(call, span) => true,
                        AstKind::VariableDeclarator(decl)
                            if path.depth() <= 1
                                && decl.init.as_ref().is_some_and(|i| i.span() == span) =>
                        {
                            (path.depth() == 0
                                || !matches!(decl.id, BindingPattern::ObjectPattern(_)))
                                && decl
                                    .id
                                    .get_binding_identifiers()
                                    .into_iter()
                                    .filter_map(|id| id.symbol_id.get())
                                    .any(|sym| self.is_symbol_changed(sym))
                        }
                        AstKind::CallExpression(call) if path.depth() <= 1 => {
                            call_arg_position(&call.arguments, span).is_some()
                                && !self.is_readonly_call(call, false)
                        }
                        _ => false,
                    };
                }
                false
            })
        })
    }
}
