//! Prove a single join at its use site. Adjacent module statements exclude
//! aliases, intervening mutations and paths that bypass the push.
use super::{Domains, Program};
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::derived_arrays::{array_values, Ctx, Val, Vals};
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingPattern, CallExpression, Expression, ForStatementLeft,
    Statement, TemplateLiteral, VariableDeclaration,
};

impl Domains {
    pub(super) fn joined_call(&self, call: &CallExpression<'_>) -> Option<&String> {
        self.joined_calls.get(&(call.span.start, call.span.end))
    }

    pub(super) fn collect_loop_joins(&mut self, program: &Program<'_>, source: &str) {
        // Earlier executable code can replace the array methods we rely on.
        let body = program.body.as_slice();
        let start = body
            .iter()
            .take_while(|s| matches!(s, Statement::ImportDeclaration(_)))
            .count();
        if let Some(window) = body.get(start..start + 4) {
            if let Some((span, text)) = recover(window, source) {
                self.joined_calls.insert(span, text);
            }
        }
    }
}

fn binding<'a>(decl: &'a VariableDeclaration<'a>) -> Option<(&'a str, Option<&'a Expression<'a>>)> {
    let [item] = decl.declarations.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(id) = &item.id else {
        return None;
    };
    decl.kind
        .is_const()
        .then_some((id.name.as_str(), item.init.as_ref()))
}

fn method<'a>(
    call: &'a CallExpression<'a>,
    receiver: &str,
    method: &str,
) -> Option<&'a Argument<'a>> {
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    let [arg] = call.arguments.as_slice() else {
        return None;
    };
    (!call.optional
        && !member.optional
        && member.property.name == method
        && member.object.is_specific_id(receiver))
    .then_some(arg)
}

fn recover(window: &[Statement<'_>], source: &str) -> Option<((u32, u32), String)> {
    let [Statement::VariableDeclaration(input), Statement::VariableDeclaration(output), Statement::ForOfStatement(stmt), Statement::ExpressionStatement(use_site)] =
        window
    else {
        return None;
    };
    let (list, Some(init)) = binding(input)? else {
        return None;
    };
    let (Expression::ArrayExpression(array), true) =
        super::super::relation::unwrap_const_preserving(init)
    else {
        return None;
    };
    let (arms, Some(Expression::ArrayExpression(empty))) = binding(output)? else {
        return None;
    };
    let ForStatementLeft::VariableDeclaration(left) = &stmt.left else {
        return None;
    };
    let (row, None) = binding(left)? else {
        return None;
    };
    if stmt.r#await
        || !empty.elements.is_empty()
        || row == arms
        || row == list
        || list == arms
        || !stmt.right.is_specific_id(list)
        || !(1..=64).contains(&array.elements.len())
        || !array
            .elements
            .iter()
            .all(|element| matches!(element, ArrayExpressionElement::ObjectExpression(_)))
    {
        return None;
    }
    let template = pushed(&stmt.body, arms)?;
    let (span, sep) = joined(&use_site.expression, arms)?;
    let values = array_values(array, &Ctx::new(&Vals::default(), source)).ok()?;
    let text = render(template, row, &values, &sep)?;
    Some((span, text))
}

fn pushed<'a>(body: &'a Statement<'a>, arms: &str) -> Option<&'a TemplateLiteral<'a>> {
    let Statement::BlockStatement(block) = body else {
        return None;
    };
    let [Statement::ExpressionStatement(push)] = block.body.as_slice() else {
        return None;
    };
    let Expression::CallExpression(push) = &push.expression else {
        return None;
    };
    let Argument::TemplateLiteral(template) = method(push, arms, "push")? else {
        return None;
    };
    Some(template)
}

fn joined(expr: &Expression<'_>, arms: &str) -> Option<((u32, u32), String)> {
    let Expression::AwaitExpression(wait) = expr else {
        return None;
    };
    let Expression::CallExpression(exec) = &wait.argument else {
        return None;
    };
    if !matches!(exec.callee, Expression::Identifier(_)) {
        return None;
    }
    let Some(Argument::TemplateLiteral(sql)) = exec.arguments.first() else {
        return None;
    };
    let [Expression::CallExpression(join)] = sql.expressions.as_slice() else {
        return None;
    };
    let Argument::StringLiteral(sep) = method(join, arms, "join")? else {
        return None;
    };
    Some((
        (join.span.start, join.span.end),
        js_literal(sep).into_owned(),
    ))
}

fn render(template: &TemplateLiteral<'_>, row: &str, values: &[Val], sep: &str) -> Option<String> {
    let mut text = String::new();
    for (i, value) in values.iter().enumerate() {
        let Val::Obj(fields) = value else { return None };
        if i > 0 {
            text.push_str(sep);
        }
        for (index, quasi) in template.quasis.iter().enumerate() {
            text.push_str(quasi.value.cooked?.as_str()?);
            if let Some(expr) = template.expressions.get(index) {
                let Expression::StaticMemberExpression(member) = expr else {
                    return None;
                };
                if member.optional || !member.object.is_specific_id(row) {
                    return None;
                }
                let (_, Val::Str(field)) = fields
                    .iter()
                    .find(|(key, _)| key == member.property.name.as_str())?
                else {
                    return None;
                };
                text.push_str(field);
            }
            if text.len() > 4096 {
                return None;
            }
        }
    }
    Some(text)
}
