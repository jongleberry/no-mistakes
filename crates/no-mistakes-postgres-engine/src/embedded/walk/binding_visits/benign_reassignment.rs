//! `is_benign_receiver_reassignment`: a reassigned null, `undefined` or
//! fresh factory result carries no prior receiver, so it is no opaque write.

use super::super::ScopeVisitor;
use oxc_ast::ast;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn is_benign_receiver_reassignment(
        &self,
        expr: &ast::Expression<'_>,
    ) -> bool {
        let unwrapped = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr);
        match unwrapped {
            ast::Expression::NullLiteral(_) => true,
            ast::Expression::Identifier(id) => {
                id.name == "undefined" && self.lookup("undefined").is_none()
            }
            ast::Expression::UnaryExpression(u) => u.operator == ast::UnaryOperator::Void,
            _ => {
                let inner = match unwrapped {
                    ast::Expression::AwaitExpression(a) => {
                        no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&a.argument)
                    }
                    other => other,
                };
                let callee = match inner {
                    ast::Expression::CallExpression(c) => Some(&c.callee),
                    ast::Expression::NewExpression(n) => Some(&n.callee),
                    _ => None,
                };
                callee.is_some_and(|callee| {
                    match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(callee) {
                        ast::Expression::Identifier(id) => {
                            self.scoped.factories.contains(id.name.as_str())
                                && self.binding(id.name.as_str()).is_none()
                        }
                        ast::Expression::StaticMemberExpression(member) => {
                            self.namespace_expression(&member.object)
                                && self
                                    .executor_options
                                    .executor_factory_names
                                    .iter()
                                    .any(|f| f == member.property.name.as_str())
                        }
                        _ => false,
                    }
                })
            }
        }
    }
}
