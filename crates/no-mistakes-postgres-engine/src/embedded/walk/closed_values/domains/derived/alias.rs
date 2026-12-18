//! Whether a derived array can hold the very objects of its root array. Only
//! then can a write through the copy, or an export of it, reach the root.
use super::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, IdentifierReference, StaticMemberExpression};
use oxc_ast_visit::{walk, Visit};

pub(in super::super) fn aliases_root(spread: &Expression<'_>) -> bool {
    let mut current = unwrap_ts_wrappers(spread);
    while let Expression::CallExpression(call) = current {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return true;
        };
        if member.property.name == "filter" || callback_keeps_element(call.arguments.as_slice()) {
            return true;
        }
        current = unwrap_ts_wrappers(&member.object);
    }
    false
}

fn callback_keeps_element(arguments: &[oxc_ast::ast::Argument<'_>]) -> bool {
    let Some(Expression::ArrowFunctionExpression(arrow)) = arguments
        .first()
        .and_then(|argument| argument.as_expression())
        .map(unwrap_ts_wrappers)
    else {
        return true;
    };
    let Some(BindingPattern::BindingIdentifier(param)) =
        arrow.params.items.first().map(|p| &p.pattern)
    else {
        return true;
    };
    let mut bare = Bare {
        name: param.name.as_str(),
        found: false,
    };
    bare.visit_arrow_function_expression(arrow);
    bare.found
}

// A parameter read as a bare value may be returned; `param.field` only reads.
struct Bare<'n> {
    name: &'n str,
    found: bool,
}
impl<'a> Visit<'a> for Bare<'_> {
    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        match unwrap_ts_wrappers(&member.object) {
            Expression::Identifier(id) if id.name == self.name => {}
            _ => walk::walk_static_member_expression(self, member),
        }
    }
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.found |= id.name == self.name;
    }
}
