//! Prove nonemptiness only across a straight-line run of guarded pushes.
//! Between the early exit and the last push, allow only fresh arrays, length
//! reads and parameter binding into those arrays. Even an unrelated call
//! could mutate an input through another alias.
use super::{lists::List, numbers};
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers as unwrap;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, LogicalOperator, Statement, UnaryOperator,
    VariableDeclarationKind,
};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::{GetSpan, Span};

pub(super) fn proven(semantic: &Semantic<'_>, decl: NodeId, list: &List) -> Option<Span> {
    let [join] = list.joins.as_slice() else {
        return None;
    };
    if list.pushes.is_empty() || !list.lengths.is_empty() {
        return None;
    }
    let nodes = semantic.nodes();
    let AstKind::FunctionBody(body) = nodes.kind(nodes.parent_id(nodes.parent_id(decl))) else {
        return None;
    };
    let first = list.pushes.iter().map(|s| s.start).min()?;
    let end = body.statements.partition_point(|s| s.span().end <= first);
    let index = body.statements[..end]
        .iter()
        .rposition(|s| matches!(s, Statement::IfStatement(_)))?;
    let Statement::IfStatement(guard) = &body.statements[index] else {
        return None;
    };
    let Expression::UnaryExpression(not) = unwrap(&guard.test) else {
        return None;
    };
    if not.operator != UnaryOperator::LogicalNot
        || guard.alternate.is_some()
        || !matches!(single(&guard.consequent)?, Statement::ReturnStatement(_))
    {
        return None;
    }
    let mut expected = FxHashSet::default();
    inputs(semantic, &not.argument, &mut expected)?;
    let mut fresh = FxHashSet::default();
    let mut pending: FxHashSet<_> = list.pushes.iter().copied().collect();
    for stmt in &body.statements[index + 1..] {
        if stmt.span().end > join.start {
            return None;
        }
        match stmt {
            Statement::VariableDeclaration(vars) if vars.kind == VariableDeclarationKind::Const => {
                for var in &vars.declarations {
                    let BindingPattern::BindingIdentifier(id) = &var.id else {
                        return None;
                    };
                    if !matches!(var.init.as_ref()?, Expression::ArrayExpression(a) if a.elements.is_empty())
                    {
                        return None;
                    }
                    fresh.insert(semantic.scoping().symbol_declaration(id.symbol_id.get()?));
                }
            }
            Statement::IfStatement(branch) if branch.alternate.is_none() => {
                let input = length(semantic, &branch.test)?;
                let Statement::ExpressionStatement(statement) = single(&branch.consequent)? else {
                    return None;
                };
                let Expression::CallExpression(push) = &statement.expression else {
                    return None;
                };
                if !pending.remove(&push.span)
                    || !expected.remove(&input)
                    || !closed_fragment(semantic, push, input, &fresh, decl)
                {
                    return None;
                }
                if pending.is_empty() {
                    return expected.is_empty().then_some(*join);
                }
            }
            _ => return None,
        }
    }
    None
}

// A second statement can change the inputs or undo the push.
fn single<'a, 'b>(statement: &'b Statement<'a>) -> Option<&'b Statement<'a>> {
    match statement {
        Statement::BlockStatement(block) => {
            let [only] = block.body.as_slice() else {
                return None;
            };
            Some(only)
        }
        _ => Some(statement),
    }
}

fn inputs(
    semantic: &Semantic<'_>,
    expr: &Expression<'_>,
    found: &mut FxHashSet<NodeId>,
) -> Option<()> {
    if let Expression::LogicalExpression(or) = unwrap(expr) {
        if or.operator != LogicalOperator::Or {
            return None;
        }
        inputs(semantic, &or.left, found)?;
        inputs(semantic, &or.right, found)
    } else {
        found.insert(length(semantic, expr)?);
        Some(())
    }
}

fn length(semantic: &Semantic<'_>, expr: &Expression<'_>) -> Option<NodeId> {
    let Expression::StaticMemberExpression(member) = unwrap(expr) else {
        return None;
    };
    let Expression::Identifier(id) = unwrap(&member.object) else {
        return None;
    };
    if member.optional
        || member.property.name != "length"
        || !numbers::array(semantic, &member.object)
    {
        return None;
    }
    numbers::declaration(semantic, id)
}

fn closed_fragment(
    semantic: &Semantic<'_>,
    push: &CallExpression<'_>,
    input: NodeId,
    fresh: &FxHashSet<NodeId>,
    list: NodeId,
) -> bool {
    let [arg] = push.arguments.as_slice() else {
        return false;
    };
    match arg.as_expression() {
        Some(Expression::StringLiteral(text)) => !text.value.is_empty(),
        Some(Expression::TemplateLiteral(text)) => {
            let has_text = text
                .quasis
                .iter()
                .any(|q| q.value.cooked.as_ref().is_some_and(|s| !s.is_empty()));
            has_text
                && text
                    .expressions
                    .iter()
                    .all(|hole| binds_input(semantic, hole, input, fresh, list))
        }
        _ => false,
    }
}

fn binds_input(
    semantic: &Semantic<'_>,
    hole: &Expression<'_>,
    input: NodeId,
    fresh: &FxHashSet<NodeId>,
    list: NodeId,
) -> bool {
    let Expression::CallExpression(call) = hole else {
        return false;
    };
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return false;
    };
    let Expression::Identifier(receiver) = &member.object else {
        return false;
    };
    let [value] = call.arguments.as_slice() else {
        return false;
    };
    let Some(Expression::Identifier(id)) = value.as_expression() else {
        return false;
    };
    !call.optional
        && !member.optional
        && member.property.name == "push"
        && numbers::declaration(semantic, receiver)
            .is_some_and(|id| id != list && fresh.contains(&id))
        && numbers::declaration(semantic, id) == Some(input)
}
