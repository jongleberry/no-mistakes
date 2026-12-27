use super::super::changes::is_readonly_condition_parent;
use super::super::constants::ReadConstants;
use super::super::member_path::is_transparent_wrapper;
use oxc_ast::ast::Statement;
use oxc_ast::AstKind;
use oxc_span::{GetSpan, Span};

pub(super) enum ExportsRoot {
    Found(Span),
    DirectWrite(Span),
    Other,
}

fn is_exports_member(parent: AstKind<'_>, span: Span) -> bool {
    match parent {
        AstKind::StaticMemberExpression(read) => {
            read.object.span() == span && read.property.name == "exports"
        }
        AstKind::ComputedMemberExpression(read) => {
            read.object.span() == span
                && read
                    .static_property_name()
                    .is_none_or(|name| name == "exports")
        }
        _ => false,
    }
}

pub(super) fn find_exports_root<'ast>(
    parents: &mut impl Iterator<Item = AstKind<'ast>>,
    span: &mut Span,
) -> ExportsRoot {
    for parent in parents {
        if is_transparent_wrapper(parent) {
            *span = parent.span();
            continue;
        }
        if is_exports_member(parent, *span) {
            return ExportsRoot::Found(parent.span());
        }
        if matches!(
            parent,
            AstKind::StaticMemberExpression(m)
                if m.object.span() == *span && m.property.name != "exports"
        ) || is_readonly_condition_parent(parent, *span)
        {
            return ExportsRoot::Other;
        }
        return ExportsRoot::DirectWrite(parent.span());
    }
    ExportsRoot::Other
}

pub(super) fn collect_module_returns(
    stmts: &[Statement<'_>],
    out: &mut Vec<u32>,
    rc: &ReadConstants<'_>,
) {
    for stmt in stmts {
        visit_module_stmt(stmt, out, rc);
    }
}

fn visit_module_stmt(stmt: &Statement<'_>, out: &mut Vec<u32>, rc: &ReadConstants<'_>) {
    rc.record_return_scan();
    match stmt {
        Statement::ReturnStatement(_) => out.push(stmt.span().start),
        Statement::BlockStatement(b) => collect_module_returns(&b.body, out, rc),
        Statement::IfStatement(s) => {
            visit_module_stmt(&s.consequent, out, rc);
            if let Some(alt) = &s.alternate {
                visit_module_stmt(alt, out, rc);
            }
        }
        Statement::LabeledStatement(s) => visit_module_stmt(&s.body, out, rc),
        Statement::SwitchStatement(s) => {
            s.cases
                .iter()
                .for_each(|c| collect_module_returns(&c.consequent, out, rc));
        }
        Statement::TryStatement(s) => {
            collect_module_returns(&s.block.body, out, rc);
            if let Some(h) = &s.handler {
                collect_module_returns(&h.body.body, out, rc);
            }
            if let Some(f) = &s.finalizer {
                collect_module_returns(&f.body, out, rc);
            }
        }
        Statement::WhileStatement(s) => visit_module_stmt(&s.body, out, rc),
        Statement::DoWhileStatement(s) => visit_module_stmt(&s.body, out, rc),
        Statement::ForStatement(s) => visit_module_stmt(&s.body, out, rc),
        Statement::ForInStatement(s) => visit_module_stmt(&s.body, out, rc),
        Statement::ForOfStatement(s) => visit_module_stmt(&s.body, out, rc),
        _ => {}
    }
}
