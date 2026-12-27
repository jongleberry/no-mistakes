use crate::test_flow::LOCATORS;
use oxc_ast::{
    ast::{CallExpression, Expression, IdentifierReference},
    AstKind,
};

const READS: &[&str] = &[
    "count",
    "getAttribute",
    "innerText",
    "inputValue",
    "isChecked",
    "isDisabled",
    "isEditable",
    "isEnabled",
    "isHidden",
    "isVisible",
    "textContent",
    "url",
];

pub(in crate::test_flow) fn is_state_read(name: &str) -> bool {
    READS.contains(&name)
}

pub(super) enum ReadRoot<'a, 'ast> {
    Name(&'a IdentifierReference<'ast>),
    /// A field of `this`, such as a page object's locator.
    Field,
}

/// What a locator or state read is made on; `None` for any other call.
pub(super) fn read_root<'a, 'ast>(call: &'a CallExpression<'ast>) -> Option<ReadRoot<'a, 'ast>> {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return None;
    };
    let name = member.property.name.as_str();
    if !READS.contains(&name) && !LOCATORS.contains(&name) {
        return None;
    }
    let mut receiver = member.object.get_inner_expression();
    let mut through_field = false;
    loop {
        receiver = match receiver {
            Expression::Identifier(id) => return Some(ReadRoot::Name(id)),
            Expression::ThisExpression(_) => return through_field.then_some(ReadRoot::Field),
            Expression::StaticMemberExpression(member) => {
                through_field = true;
                member.object.get_inner_expression()
            }
            Expression::CallExpression(call) => {
                let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression()
                else {
                    return None;
                };
                if !LOCATORS.contains(&member.property.name.as_str()) {
                    return None;
                }
                member.object.get_inner_expression()
            }
            _ => return None,
        };
    }
}

pub(super) fn is_operation(kind: AstKind<'_>) -> bool {
    // Literal spreads copy stored values. Getter bodies and evaluated entries
    // record their own calls. An opaque spread can itself trigger a getter.
    if let AstKind::SpreadElement(spread) = kind {
        return !matches!(
            spread.argument.get_inner_expression(),
            Expression::ObjectExpression(_) | Expression::ArrayExpression(_)
        );
    }
    matches!(
        kind,
        AstKind::CallExpression(_)
            | AstKind::NewExpression(_)
            | AstKind::AwaitExpression(_)
            | AstKind::TaggedTemplateExpression(_)
            | AstKind::StaticMemberExpression(_)
            | AstKind::ComputedMemberExpression(_)
    )
}

pub(super) fn is_function(kind: AstKind<'_>) -> bool {
    matches!(
        kind,
        AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
    )
}

// Await resolves the container itself. Stored fields and elements do not
// become active, while nested calls and thenable hooks have their own checks.
pub(super) fn awaits_value(kind: AstKind<'_>) -> bool {
    matches!(kind, AstKind::AwaitExpression(expr) if !matches!(
        expr.argument.get_inner_expression(),
        Expression::ArrayExpression(_) | Expression::ObjectExpression(_)
    ))
}
