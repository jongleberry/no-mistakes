use super::extract_held_client_closure::{loop_body, PathState};
use super::extract_held_client_release::release_statement_name;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, Statement};

pub(super) fn classify_call(call: &CallExpression<'_>, name: &str, state: &mut PathState) {
    if call.optional {
        return;
    }
    match unwrap_ts_wrappers(&call.callee) {
        Expression::Identifier(id) if id.name == "fetch" => state.bad_external = true,
        Expression::StaticMemberExpression(member) if !member.optional => {
            classify_member(member, name, state);
        }
        _ => {}
    }
}

fn classify_member(
    member: &oxc_ast::ast::StaticMemberExpression<'_>,
    name: &str,
    state: &mut PathState,
) {
    let prop = member.property.name.as_str();
    if prop == "query" || prop == "connect" {
        let same = matches!(
            unwrap_ts_wrappers(&member.object),
            Expression::Identifier(id) if id.name == name
        );
        if !same {
            state.bad_pool = true;
        }
    } else if prop == "fetch"
        && matches!(
            unwrap_ts_wrappers(&member.object),
            Expression::Identifier(id) if id.name == "globalThis"
        )
    {
        state.bad_external = true;
    }
}

pub(super) fn collect_release_names(statements: &[Statement<'_>], names: &mut Vec<String>) {
    for stmt in statements {
        if let Some(name) = release_statement_name(stmt) {
            names.push(name.to_owned());
        }
        match stmt {
            Statement::BlockStatement(block) => collect_release_names(&block.body, names),
            Statement::IfStatement(if_stmt) => {
                collect_release_names(std::slice::from_ref(&if_stmt.consequent), names);
                if let Some(alt) = &if_stmt.alternate {
                    collect_release_names(std::slice::from_ref(alt), names);
                }
            }
            Statement::TryStatement(try_stmt) => {
                collect_release_names(&try_stmt.block.body, names);
                if let Some(handler) = &try_stmt.handler {
                    collect_release_names(&handler.body.body, names);
                }
                if let Some(finalizer) = &try_stmt.finalizer {
                    collect_release_names(&finalizer.body, names);
                }
            }
            Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_)
            | Statement::ForStatement(_)
            | Statement::ForInStatement(_)
            | Statement::ForOfStatement(_) => {
                if let Some(body) = loop_body(stmt) {
                    collect_release_names(std::slice::from_ref(body), names);
                }
            }
            Statement::SwitchStatement(switch_stmt) => {
                for case in &switch_stmt.cases {
                    collect_release_names(&case.consequent, names);
                }
            }
            _ => {}
        }
    }
}
