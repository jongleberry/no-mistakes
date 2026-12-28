use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;
use std::ops::Range;

#[derive(Clone)]
pub(super) struct Site {
    pub offset: u32,
    pub function: Option<NodeId>,
    pub scope: Option<Range<u32>>,
    pub uncertain: bool,
    pub timing_uncertain: bool,
}

// Follow immediate calls back to their execution sites. A callback handed to
// the runner stays in its own scope. An uncalled declaration never runs.
pub(super) fn sites(semantic: &Semantic<'_>, id: NodeId, offset: u32) -> Vec<Site> {
    let nodes = semantic.nodes();
    let mut pending = vec![(id, offset, false, false)];
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();
    while let Some((id, offset, mut uncertain, timing_uncertain)) = pending.pop() {
        if !seen.insert((id, uncertain, timing_uncertain)) {
            continue;
        }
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
                    uncertain |= conditional(kind, offset);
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
                let detached = asynchronous
                    && !matches!(nodes.parent_kind(call_id), AstKind::AwaitExpression(_));
                pending.push((
                    call_id,
                    call.span.start,
                    uncertain || detached,
                    timing_uncertain || detached,
                ));
                expanded = true;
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
        if !expanded {
            result.push(Site {
                offset,
                function,
                scope,
                uncertain,
                timing_uncertain,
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
        .any(can_exit)
}

// Walk statement bodies only. Returns in nested functions cannot skip this mock.
fn can_exit(statement: &oxc_ast::ast::Statement<'_>) -> bool {
    use oxc_ast::ast::Statement;
    match statement {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::IfStatement(s) => {
            can_exit(&s.consequent) || s.alternate.as_ref().is_some_and(can_exit)
        }
        Statement::BlockStatement(s) => s.body.iter().any(can_exit),
        Statement::SwitchStatement(s) => s
            .cases
            .iter()
            .any(|case| case.consequent.iter().any(can_exit)),
        Statement::ForStatement(s) => can_exit(&s.body),
        Statement::ForInStatement(s) => can_exit(&s.body),
        Statement::ForOfStatement(s) => can_exit(&s.body),
        Statement::WhileStatement(s) => can_exit(&s.body),
        Statement::DoWhileStatement(s) => can_exit(&s.body),
        Statement::LabeledStatement(s) => can_exit(&s.body),
        Statement::WithStatement(s) => can_exit(&s.body),
        Statement::TryStatement(s) => {
            s.block.body.iter().any(can_exit)
                || s.handler
                    .as_ref()
                    .is_some_and(|h| h.body.body.iter().any(can_exit))
                || s.finalizer
                    .as_ref()
                    .is_some_and(|f| f.body.iter().any(can_exit))
        }
        _ => false,
    }
}
