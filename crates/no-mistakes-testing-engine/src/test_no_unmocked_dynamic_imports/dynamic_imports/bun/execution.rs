use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;
use std::ops::Range;

#[derive(Clone)]
pub(super) struct Site {
    pub position: Vec<u32>,
    pub function: Option<NodeId>,
    pub scope: Option<Range<u32>>,
    pub uncertain: bool,
    pub expanded: bool,
}

// Follow immediate calls back to their execution sites. A callback handed to
// the runner stays in its own scope. An uncalled declaration never runs.
pub(super) fn sites(semantic: &Semantic<'_>, id: NodeId, offset: u32) -> Vec<Site> {
    let nodes = semantic.nodes();
    // At a shared call the earliest load is the strictest obligation,
    // and the earliest registration provides the broadest coverage.
    // Finish each depth before visiting its callers, keeping one path
    // per call and certainty at that depth instead of all combinations.
    let mut pending = std::collections::BTreeMap::from([((1, id, false), vec![offset])]);
    let mut result = Vec::new();
    while let Some(((_, id, mut uncertain), position)) = pending.pop_first() {
        let mut scope = None;
        let mut function = None;
        let mut expanded = false;
        for parent in nodes.ancestors(id) {
            let (symbol, asynchronous) = match parent.kind() {
                AstKind::Function(f) if !f.generator => (
                    f.id.as_ref().and_then(|name| name.symbol_id.get()),
                    f.r#async,
                ),
                AstKind::ArrowFunctionExpression(f) => (None, f.r#async),
                AstKind::Function(_) => {
                    expanded = true;
                    break;
                }
                kind => {
                    uncertain |= conditional(kind, position[0]);
                    continue;
                }
            };
            let span = parent.span();
            function = Some(parent.id());
            scope = Some(span.start..span.end);
            let mut outer = nodes
                .ancestors(parent.id())
                .skip_while(|n| matches!(n.kind(), AstKind::ParenthesizedExpression(_)));
            let mut add = |call: &oxc_ast::ast::CallExpression<'_>| {
                let call_id = call.node_id.get();
                // Recursion closes this path only. Another call to the same
                // helper in this wrapper can lie on the other side of a load.
                expanded = true;
                let entry = call.span.end - 1;
                if position[..position.len() - 1].contains(&entry) {
                    return;
                }
                let detached = asynchronous
                    && !matches!(nodes.parent_kind(call_id), AstKind::AwaitExpression(_));
                // Arguments run before entry. Keep each enclosing call in the
                // ordering key, even when two helpers share an outer call.
                let mut path = vec![entry];
                path.extend_from_slice(&position);
                let key = (path.len(), call_id, uncertain || detached || call.optional);
                let prior = pending.entry(key).or_insert_with(|| path.clone());
                if path < *prior {
                    *prior = path;
                }
            };
            let symbol = match outer.next().map(|n| n.kind()) {
                Some(AstKind::CallExpression(call)) if call.callee.span().end >= span.end => {
                    add(call);
                    None
                }
                Some(AstKind::VariableDeclarator(v)) => {
                    v.id.get_binding_identifier()
                        .and_then(|i| i.symbol_id.get())
                }
                _ => symbol,
            };
            if let Some(symbol) = symbol {
                let scopes = semantic.scoping();
                for reference in scopes.get_resolved_references(symbol) {
                    let node = reference.node_id();
                    if let AstKind::CallExpression(call) = nodes.parent_kind(node) {
                        if call.callee.span() == nodes.get_node(node).span()
                            && !scopes.symbol_is_mutated(symbol)
                        {
                            add(call);
                        }
                    }
                }
            }
            break;
        }
        if !expanded || function.is_some() {
            result.push(Site {
                position,
                function,
                scope,
                uncertain,
                expanded,
            });
        }
    }
    result
}

fn conditional(kind: AstKind<'_>, offset: u32) -> bool {
    match kind {
        AstKind::IfStatement(_)
        | AstKind::ConditionalExpression(_)
        | AstKind::SwitchStatement(_)
        | AstKind::TryStatement(_)
        | AstKind::CatchClause(_)
        | AstKind::ForStatement(_)
        | AstKind::ForInStatement(_)
        | AstKind::ForOfStatement(_)
        | AstKind::WhileStatement(_)
        | AstKind::DoWhileStatement(_) => true,
        AstKind::FormalParameter(param) => param.initializer.is_some(),
        AstKind::AssignmentPattern(_) => true,
        AstKind::AssignmentExpression(expr) => {
            expr.operator.is_logical() && offset >= expr.right.span().start
        }
        // The receiver executes before the optional check. Only arguments
        // and computed keys to its right can be skipped.
        AstKind::CallExpression(call) => {
            offset > call.callee.span().end
                && (call.optional || super::references::optional_receiver(&call.callee))
        }
        AstKind::ComputedMemberExpression(member) => {
            offset > member.object.span().end
                && (member.optional || super::references::optional_receiver(&member.object))
        }
        AstKind::LogicalExpression(expr) => offset >= expr.right.span().start,
        AstKind::FunctionBody(body) => exits(&body.statements, offset),
        AstKind::BlockStatement(block) => exits(&block.body, offset),
        _ => false,
    }
}

fn exits(statements: &[oxc_ast::ast::Statement<'_>], offset: u32) -> bool {
    statements
        .iter()
        .take_while(|s| s.span().end <= offset)
        .any(|statement| can_exit(statement, &|_| true))
}

// Walk statement bodies only. Returns in nested functions cannot skip this mock.
fn can_exit(statement: &oxc_ast::ast::Statement<'_>, escapes: &dyn Fn(&str) -> bool) -> bool {
    use oxc_ast::ast::Statement;
    let visit = |child| can_exit(child, escapes);
    match statement {
        Statement::BreakStatement(s) => s
            .label
            .as_ref()
            .is_some_and(|label| escapes(label.name.as_str())),
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::IfStatement(s) => {
            visit(&s.consequent) || s.alternate.as_ref().is_some_and(visit)
        }
        Statement::BlockStatement(s) => s.body.iter().any(visit),
        Statement::SwitchStatement(s) => {
            s.cases.iter().any(|case| case.consequent.iter().any(visit))
        }
        Statement::ForStatement(s) => visit(&s.body),
        Statement::ForInStatement(s) => visit(&s.body),
        Statement::ForOfStatement(s) => visit(&s.body),
        Statement::WhileStatement(s) => visit(&s.body),
        Statement::DoWhileStatement(s) => visit(&s.body),
        // A break caught inside this preceding statement rejoins before the mock.
        Statement::LabeledStatement(s) => can_exit(&s.body, &|label| {
            label != s.label.name.as_str() && escapes(label)
        }),
        Statement::WithStatement(s) => visit(&s.body),
        Statement::TryStatement(s) => {
            s.block.body.iter().any(visit)
                || s.handler
                    .as_ref()
                    .is_some_and(|h| h.body.body.iter().any(visit))
                || s.finalizer
                    .as_ref()
                    .is_some_and(|f| f.body.iter().any(visit))
        }
        _ => false,
    }
}
