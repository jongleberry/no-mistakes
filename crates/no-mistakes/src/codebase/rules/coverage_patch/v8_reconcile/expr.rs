use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, FormalParameters, Statement, VariableDeclaration,
};
use oxc_span::GetSpan;
use std::collections::HashSet;

use super::super::executable::span_lines;

pub(super) enum ProofStep {
    /// Simple straight-line statement whose `[start..=end]` hits prove execution.
    Continue((u32, u32)),
    /// Non-executing / type-only / hoisted item that proves nothing.
    Skip,
    /// Terminator or control-flow header: optional `[start..=end]` header expression
    /// executes on entry before branching, after which later statements are not dominated.
    BranchHeader(Option<(u32, u32)>),
}

pub(super) fn collect_param_names<'a>(params: &FormalParameters<'a>, out: &mut HashSet<&'a str>) {
    for param in &params.items {
        collect_pattern_names(&param.pattern, out);
    }
    if let Some(rest) = &params.rest {
        collect_pattern_names(&rest.rest.argument, out);
    }
}

pub(super) fn collect_pattern_names<'a>(pattern: &BindingPattern<'a>, out: &mut HashSet<&'a str>) {
    match pattern {
        BindingPattern::BindingIdentifier(ident) => {
            out.insert(ident.name.as_str());
        }
        BindingPattern::ObjectPattern(obj) => {
            for prop in &obj.properties {
                collect_pattern_names(&prop.value, out);
            }
            if let Some(rest) = &obj.rest {
                collect_pattern_names(&rest.argument, out);
            }
        }
        BindingPattern::ArrayPattern(arr) => {
            for elem in arr.elements.iter().flatten() {
                collect_pattern_names(elem, out);
            }
            if let Some(rest) = &arr.rest {
                collect_pattern_names(&rest.argument, out);
            }
        }
        BindingPattern::AssignmentPattern(assign) => {
            collect_pattern_names(&assign.left, out);
        }
    }
}

pub(super) fn collect_block_decls<'a>(stmts: &[Statement<'a>], out: &mut HashSet<&'a str>) {
    for stmt in stmts {
        let decl = match stmt {
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            _ => stmt.as_declaration(),
        };
        match decl {
            Some(Declaration::VariableDeclaration(var_decl)) => {
                for d in &var_decl.declarations {
                    collect_pattern_names(&d.id, out);
                }
            }
            Some(Declaration::FunctionDeclaration(func)) => {
                if let Some(id) = &func.id {
                    out.insert(id.name.as_str());
                }
            }
            Some(Declaration::ClassDeclaration(class)) => {
                if let Some(id) = &class.id {
                    out.insert(id.name.as_str());
                }
            }
            _ => {}
        }
    }
}

pub(super) fn imported_property_var_decl<'a>(
    stmt: &'a Statement<'a>,
    imports: &HashSet<&'a str>,
    scopes: &[HashSet<&'a str>],
) -> Option<&'a VariableDeclaration<'a>> {
    let decl = match stmt {
        Statement::ExportDeclaration(export) => &export.declaration,
        _ => stmt.as_declaration()?,
    };
    let Declaration::VariableDeclaration(var_decl) = decl else {
        return None;
    };
    if var_decl.declare || var_decl.declarations.is_empty() {
        return None;
    }
    let all_imported_props = var_decl.declarations.iter().all(|d| {
        matches!(d.id, BindingPattern::BindingIdentifier(_))
            && d.init
                .as_ref()
                .is_some_and(|init| is_static_imported_member_chain(init, imports, scopes))
    });
    all_imported_props.then_some(var_decl.as_ref())
}

fn is_static_imported_member_chain<'a>(
    mut expr: &Expression<'a>,
    imports: &HashSet<&'a str>,
    scopes: &[HashSet<&'a str>],
) -> bool {
    let mut member_depth = 0usize;
    loop {
        match expr {
            Expression::ParenthesizedExpression(inner) => expr = &inner.expression,
            Expression::TSAsExpression(inner) => expr = &inner.expression,
            Expression::TSSatisfiesExpression(inner) => expr = &inner.expression,
            Expression::TSNonNullExpression(inner) => expr = &inner.expression,
            Expression::StaticMemberExpression(member) if !member.optional => {
                member_depth += 1;
                expr = &member.object;
            }
            Expression::ComputedMemberExpression(member)
                if !member.optional
                    && matches!(
                        &member.expression,
                        Expression::StringLiteral(_) | Expression::NumericLiteral(_)
                    ) =>
            {
                member_depth += 1;
                expr = &member.object;
            }
            Expression::Identifier(ident) => {
                let name = ident.name.as_str();
                return member_depth >= 1
                    && imports.contains(name)
                    && !scopes.iter().any(|scope| scope.contains(name));
            }
            _ => return false,
        }
    }
}

pub(super) fn classify_proof_step(stmt: &Statement<'_>, line_starts: &[usize]) -> ProofStep {
    match stmt {
        Statement::EmptyStatement(_) => ProofStep::Skip,
        Statement::FunctionDeclaration(_)
        | Statement::ClassDeclaration(_)
        | Statement::TSTypeAliasDeclaration(_)
        | Statement::TSInterfaceDeclaration(_)
        | Statement::TSGlobalDeclaration(_) => ProofStep::Skip,
        Statement::TSNamespaceDeclaration(ns) if ns.declare => ProofStep::Skip,
        Statement::TSEnumDeclaration(enm) if enm.declare => ProofStep::Skip,
        Statement::VariableDeclaration(var_decl) if var_decl.declare => ProofStep::Skip,
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::FunctionDeclaration(_)
            | Declaration::ClassDeclaration(_)
            | Declaration::TSTypeAliasDeclaration(_)
            | Declaration::TSInterfaceDeclaration(_)
            | Declaration::TSGlobalDeclaration(_) => ProofStep::Skip,
            Declaration::VariableDeclaration(v) if v.declare => ProofStep::Skip,
            _ => ProofStep::Continue(span_lines(line_starts, stmt.span())),
        },
        Statement::ReturnStatement(_)
        | Statement::ThrowStatement(_)
        | Statement::BreakStatement(_)
        | Statement::ContinueStatement(_) => {
            ProofStep::BranchHeader(Some(span_lines(line_starts, stmt.span())))
        }
        Statement::IfStatement(if_stmt) => {
            ProofStep::BranchHeader(Some(span_lines(line_starts, if_stmt.test.span())))
        }
        Statement::SwitchStatement(switch_stmt) => {
            ProofStep::BranchHeader(Some(span_lines(line_starts, switch_stmt.discriminant.span())))
        }
        Statement::WhileStatement(while_stmt) => {
            ProofStep::BranchHeader(Some(span_lines(line_starts, while_stmt.test.span())))
        }
        Statement::ForInStatement(for_in) => {
            ProofStep::BranchHeader(Some(span_lines(line_starts, for_in.right.span())))
        }
        Statement::ForOfStatement(for_of) => {
            ProofStep::BranchHeader(Some(span_lines(line_starts, for_of.right.span())))
        }
        Statement::ForStatement(for_stmt) => {
            let span = for_stmt
                .init
                .as_ref()
                .map(|init| init.span())
                .or_else(|| for_stmt.test.as_ref().map(|test| test.span()));
            ProofStep::BranchHeader(span.map(|s| span_lines(line_starts, s)))
        }
        Statement::TryStatement(_)
        | Statement::DoWhileStatement(_)
        | Statement::WithStatement(_)
        | Statement::LabeledStatement(_) => ProofStep::BranchHeader(None),
        _ => ProofStep::Continue(span_lines(line_starts, stmt.span())),
    }
}
