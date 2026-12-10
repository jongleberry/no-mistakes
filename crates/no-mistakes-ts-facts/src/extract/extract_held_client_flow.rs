use super::extract_held_client::HeldClientCheckout;
use super::extract_held_client_flow_control::cover_control;
use super::extract_held_client_helpers::awaited_connect_span;
use super::extract_held_client_hold::{close_name, extend, flush, Hold};
use super::extract_held_client_release::{
    assignment_statement_name, release_statement_name, statement_releases,
};
use crate::extract::CallableId;
use crate::fx::FxHashSet;
use oxc_ast::ast::{BindingPattern, Statement, VariableDeclarationKind, VariableDeclarator};
use oxc_span::GetSpan;

pub(super) fn cover_statements(
    statements: &[Statement<'_>],
    owner: Option<CallableId>,
    active: &mut Vec<Hold>,
    out: &mut Vec<HeldClientCheckout>,
    seen: &mut FxHashSet<usize>,
) {
    seen.insert(statements.as_ptr() as usize);
    for stmt in statements {
        if take_declaration(stmt, active) {
            continue;
        }
        if let Some(name) = release_statement_name(stmt) {
            close_name(active, name, stmt.span().start, owner, out);
            continue;
        }
        if let Some(name) = assignment_statement_name(stmt) {
            extend(active, stmt.span().end);
            flush(active, owner, out);
            active.retain(|hold| hold.name != name);
            continue;
        }
        if is_skippable(stmt) {
            continue;
        }
        if is_control(stmt) {
            if active
                .iter()
                .any(|hold| statement_releases(stmt, &hold.name))
            {
                cover_control(stmt, active, owner, out, seen);
            } else {
                extend(active, stmt.span().end);
            }
            continue;
        }
        if is_abrupt(stmt) {
            extend(active, stmt.span().end);
            flush(active, owner, out);
            active.clear();
            return;
        }
        extend(active, stmt.span().end);
    }
    flush(active, owner, out);
}

fn take_declaration(stmt: &Statement<'_>, active: &mut Vec<Hold>) -> bool {
    let Statement::VariableDeclaration(decl) = stmt else {
        return false;
    };
    let before = active.len();
    extend(active, stmt.span().end);
    if matches!(
        decl.kind,
        VariableDeclarationKind::Const
            | VariableDeclarationKind::Let
            | VariableDeclarationKind::Using
            | VariableDeclarationKind::AwaitUsing
    ) {
        for declarator in &decl.declarations {
            if let Some(hold) = connect_hold(declarator) {
                active.push(hold);
            }
        }
    }
    for hold in active.iter_mut().skip(before) {
        hold.end = hold.start;
    }
    true
}

fn connect_hold(declarator: &VariableDeclarator<'_>) -> Option<Hold> {
    let BindingPattern::BindingIdentifier(ident) = &declarator.id else {
        return None;
    };
    let init = declarator.init.as_ref()?;
    let (connect_call_start, connect_call_end) = awaited_connect_span(init)?;
    let start = declarator.span.end;
    Some(Hold {
        name: ident.name.to_string(),
        connect_call_start,
        connect_call_end,
        start,
        end: start,
    })
}

pub(super) fn is_control(stmt: &Statement<'_>) -> bool {
    matches!(
        stmt,
        Statement::BlockStatement(_)
            | Statement::IfStatement(_)
            | Statement::TryStatement(_)
            | Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_)
            | Statement::ForStatement(_)
            | Statement::ForInStatement(_)
            | Statement::ForOfStatement(_)
            | Statement::SwitchStatement(_)
            | Statement::LabeledStatement(_)
    )
}

pub(super) fn is_abrupt(stmt: &Statement<'_>) -> bool {
    matches!(
        stmt,
        Statement::ReturnStatement(_)
            | Statement::ThrowStatement(_)
            | Statement::BreakStatement(_)
            | Statement::ContinueStatement(_)
    )
}

fn is_skippable(stmt: &Statement<'_>) -> bool {
    matches!(
        stmt,
        Statement::EmptyStatement(_)
            | Statement::DebuggerStatement(_)
            | Statement::FunctionDeclaration(_)
            | Statement::ClassDeclaration(_)
            | Statement::ImportDeclaration(_)
            | Statement::ExportNamedDeclaration(_)
            | Statement::ExportDefaultDeclaration(_)
            | Statement::TSTypeAliasDeclaration(_)
            | Statement::TSInterfaceDeclaration(_)
            | Statement::TSEnumDeclaration(_)
            | Statement::TSImportEqualsDeclaration(_)
    )
}
