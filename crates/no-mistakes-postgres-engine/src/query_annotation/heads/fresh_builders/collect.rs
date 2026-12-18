use super::{Candidates, Context, Initial, Root, Span};
use crate::query_annotation::heads::{append, helper_heads, syntax};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentOperator, AssignmentTarget, BindingPattern, Expression,
    VariableDeclaration, VariableDeclarationKind,
};

impl Candidates {
    pub fn declaration(&mut self, value: &VariableDeclaration<'_>, context: Context) {
        if context.function.is_none()
            || !matches!(
                value.kind,
                VariableDeclarationKind::Const | VariableDeclarationKind::Let
            )
        {
            return;
        }
        for declaration in &value.declarations {
            let BindingPattern::BindingIdentifier(id) = &declaration.id else {
                continue;
            };
            let Some(init) = declaration.init.as_ref() else {
                continue;
            };
            if let Some(root) = root(init, None) {
                self.declarations.insert(
                    (id.span.start, id.span.end),
                    Initial {
                        root,
                        span: (declaration.span.start, declaration.span.end),
                        context,
                    },
                );
            }
        }
    }
    pub fn assignment(&mut self, value: &AssignmentExpression<'_>, discarded: Option<Span>) {
        if value.operator != AssignmentOperator::Assign
            || discarded != Some((value.span.start, value.span.end))
        {
            return;
        }
        let AssignmentTarget::AssignmentTargetIdentifier(id) = &value.left else {
            return;
        };
        if let Some(root) = root(&value.right, Some(id.name.as_str())) {
            let write = (id.span.start, id.span.end);
            for receiver in &root.self_receivers {
                self.self_receiver_writes.insert(*receiver, write);
            }
            self.writes.insert(write, root);
        }
    }
}
fn root(expression: &Expression<'_>, self_name: Option<&str>) -> Option<Root> {
    let mut pending = vec![expression];
    let mut tags = Vec::new();
    let mut helpers = Vec::new();
    let mut self_receivers = Vec::new();
    let mut remaining = 255usize;
    while let Some(mut expression) = pending.pop() {
        loop {
            expression = unwrap_ts_wrappers(expression);
            let Expression::CallExpression(call) = expression else {
                break;
            };
            let Some(receiver) = append::prefix_receiver(call) else {
                break;
            };
            expression = receiver;
        }
        match expression {
            Expression::Identifier(id) if self_name == Some(id.name.as_str()) => {
                self_receivers.push((id.span.start, id.span.end));
            }
            Expression::ConditionalExpression(branch) => {
                remaining = remaining.checked_sub(1)?;
                pending.push(&branch.alternate);
                pending.push(&branch.consequent);
            }
            Expression::TaggedTemplateExpression(tagged) => {
                if !matches!(syntax::head(expression), syntax::Head::Tag) {
                    return None;
                }
                let Expression::Identifier(tag) = unwrap_ts_wrappers(&tagged.tag) else {
                    return None;
                };
                tags.push((tag.span.start, tag.span.end));
            }
            Expression::CallExpression(_) => {
                helpers.push(helper_heads::callee(expression)?);
            }
            _ => return None,
        }
    }
    (!(tags.is_empty() && helpers.is_empty() && self_receivers.is_empty())).then_some(Root {
        tags,
        helpers,
        self_receivers,
    })
}
