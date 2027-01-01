use super::{array, fields, objects, shared, unwrap_ts_wrappers, Ctx, ObjectExpression, Options};
use oxc_ast::ast::{AssignmentOperator, AssignmentTarget, Expression};

#[derive(Clone)]
pub(super) enum Change {
    Push(Vec<String>),
    Replace(Vec<String>),
    Set(usize, String),
}

/// Match the original literal in this module, so aliases share a write and
/// unrelated lists with the same patterns stay independent.
#[derive(Clone)]
pub(in super::super::super) struct Write {
    pub(super) target: u32,
    pub(super) change: Change,
}

impl Write {
    pub(in super::super::super) fn apply(
        &self,
        object: &ObjectExpression<'_>,
        ctx: &Ctx<'_, '_>,
        options: &mut Options,
        replaced: &mut bool,
    ) -> bool {
        let test = shared::property_expression_deep(object, "test", &ctx.bindings)
            .and_then(|value| objects::expression_object(value, &ctx.bindings))
            .unwrap_or(object);
        if let Change::Replace(values) = &self.change {
            if test.span.start == self.target {
                *replaced = true;
                options.include = Some(values.clone());
                return true;
            }
            return false;
        }
        // Literal identities describe the original object. After replacement
        // they cannot distinguish a stale alias from a fresh property lookup.
        if *replaced {
            return false;
        }
        let list = shared::property_expression_deep(test, "include", &ctx.bindings)
            .and_then(|value| array(value, ctx));
        if list != Some(self.target) {
            return false;
        }
        let include = options.include.get_or_insert_default();
        match &self.change {
            Change::Push(values) => include.extend_from_slice(values),
            Change::Set(index, value) => {
                if *index > include.len() {
                    return false;
                }
                match include.get_mut(*index) {
                    Some(old) => old.clone_from(value),
                    None => include.push(value.clone()),
                }
            }
            Change::Replace(_) => {}
        }
        true
    }
}

pub(super) fn operation<'a>(
    expr: &'a Expression<'_>,
    param: &str,
    source: &str,
) -> Option<(Vec<&'a str>, Change)> {
    match expr {
        Expression::CallExpression(call) => {
            let Expression::StaticMemberExpression(method) = &call.callee else {
                return None;
            };
            let (root, path) = fields::member_path(method)?;
            if root != param || method.property.name != "push" {
                return None;
            }
            let values = call
                .arguments
                .iter()
                .map(|arg| shared::optional_string(arg.as_expression()?, source))
                .collect::<Option<Vec<_>>>()?;
            Some((path, Change::Push(values)))
        }
        Expression::AssignmentExpression(assign)
            if assign.operator == AssignmentOperator::Assign =>
        {
            assignment(&assign.left, &assign.right, param, source)
        }
        _ => None,
    }
}

fn assignment<'a>(
    left: &'a AssignmentTarget<'_>,
    right: &Expression<'_>,
    param: &str,
    source: &str,
) -> Option<(Vec<&'a str>, Change)> {
    match left {
        AssignmentTarget::ComputedMemberExpression(member)
            if member.object.is_specific_id(param) =>
        {
            let Expression::NumericLiteral(index) = &member.expression else {
                return None;
            };
            if index.value.fract() != 0.0 || index.value < 0.0 {
                return None;
            }
            let index = index.value as usize;
            Some((
                Vec::new(),
                Change::Set(index, shared::optional_string(right, source)?),
            ))
        }
        AssignmentTarget::StaticMemberExpression(member) => {
            let (root, path) = fields::member_path(member)?;
            let Expression::ArrayExpression(list) = unwrap_ts_wrappers(right) else {
                return None;
            };
            let values = list
                .elements
                .iter()
                .map(|item| shared::optional_string(item.as_expression()?, source))
                .collect::<Option<Vec<_>>>()?;
            (root == param).then_some((path, Change::Replace(values)))
        }
        _ => None,
    }
}
