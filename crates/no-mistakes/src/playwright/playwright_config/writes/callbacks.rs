use super::Writes;
use oxc_ast::{
    ast::{CallExpression, Expression},
    AstKind,
};

impl Writes<'_, '_> {
    // Callback methods can expose an element or the array itself to arbitrary
    // code. Only accept callbacks whose object parameters stay local reads.
    pub(super) fn safe_callback(&self, call: &CallExpression<'_>) -> bool {
        let Some(callback) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
            return false;
        };
        let params = match callback.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) => &arrow.params,
            Expression::FunctionExpression(function) => &function.params,
            expr => {
                let Some((params, _, _)) = self.parameters(expr) else {
                    return false;
                };
                params
            }
        };
        if params.rest.is_some() {
            return false;
        }
        params.items.iter().enumerate().all(|(index, param)| {
            if index == 1
                && call
                    .callee
                    .get_member_expr()
                    .and_then(|m| m.static_property_name())
                    .and_then(|k| k.as_str())
                    != Some("toSorted")
            {
                return true;
            }
            param.pattern.get_binding_identifiers().iter().all(|id| {
                let Some(symbol) = id.symbol_id.get() else {
                    return false;
                };
                let scope = self.semantic.scoping();
                scope.get_resolved_references(symbol).all(|reference| {
                    let nodes = self.semantic.nodes();
                    let parent = nodes.parent_kind(reference.node_id());
                    matches!(parent, AstKind::StaticMemberExpression(member)
                        if matches!(member.property.name.as_str(), "name" | "testDir" | "length"))
                        && !matches!(
                            nodes.ancestor_kinds(reference.node_id()).nth(1),
                            Some(
                                AstKind::AssignmentExpression(_)
                                    | AstKind::ArrayAssignmentTarget(_)
                                    | AstKind::AssignmentTargetRest(_)
                                    | AstKind::AssignmentTargetWithDefault(_)
                                    | AstKind::AssignmentTargetPropertyProperty(_)
                                    | AstKind::ForOfStatement(_)
                                    | AstKind::ForInStatement(_)
                                    | AstKind::UpdateExpression(_)
                                    | AstKind::UnaryExpression(_)
                            )
                        )
                })
            })
        })
    }
}
