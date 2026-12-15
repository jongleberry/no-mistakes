use oxc_ast::ast::{Declaration, ExportDefaultDeclarationKind, Statement};
use oxc_span::{GetSpan, Span};

pub(super) enum ProofStep {
    /// Simple straight-line statement whose `[start..=end]` hits prove execution.
    Continue(Span),
    /// Non-executing / type-only / hoisted item that proves nothing.
    Skip,
    /// Terminator or control-flow header: optional header expression executes
    /// on entry before branching, after which later statements are not dominated.
    BranchHeader {
        stmt: Span,
        header: Option<Span>,
        allow_header_tail: bool,
    },
}

fn is_non_runtime_declaration(decl: &Declaration<'_>) -> bool {
    match decl {
        Declaration::FunctionDeclaration(_)
        | Declaration::ClassDeclaration(_)
        | Declaration::TSTypeAliasDeclaration(_)
        | Declaration::TSInterfaceDeclaration(_)
        | Declaration::TSGlobalDeclaration(_) => true,
        Declaration::TSNamespaceDeclaration(ns) => ns.declare,
        Declaration::TSEnumDeclaration(enm) => enm.declare,
        Declaration::VariableDeclaration(var_decl) => var_decl.declare,
        _ => false,
    }
}

fn is_skipped_proof_stmt(stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::EmptyStatement(_) => true,
        Statement::ExportDeclaration(export) => is_non_runtime_declaration(&export.declaration),
        Statement::ExportDefaultDeclaration(export) => matches!(
            export.declaration,
            ExportDefaultDeclarationKind::FunctionDeclaration(_)
                | ExportDefaultDeclarationKind::ClassDeclaration(_)
                | ExportDefaultDeclarationKind::TSInterfaceDeclaration(_)
        ),
        _ => stmt
            .as_declaration()
            .is_some_and(is_non_runtime_declaration),
    }
}

pub(super) fn classify_proof_step(stmt: &Statement<'_>) -> ProofStep {
    if is_skipped_proof_stmt(stmt) {
        return ProofStep::Skip;
    }
    match stmt {
        Statement::ReturnStatement(_)
        | Statement::ThrowStatement(_)
        | Statement::BreakStatement(_)
        | Statement::ContinueStatement(_) => ProofStep::BranchHeader {
            stmt: stmt.span(),
            header: Some(stmt.span()),
            allow_header_tail: false,
        },
        Statement::IfStatement(if_stmt) => ProofStep::BranchHeader {
            stmt: if_stmt.span,
            header: Some(if_stmt.test.span()),
            allow_header_tail: true,
        },
        Statement::SwitchStatement(switch_stmt) => ProofStep::BranchHeader {
            stmt: switch_stmt.span,
            header: Some(switch_stmt.discriminant.span()),
            allow_header_tail: true,
        },
        Statement::WhileStatement(_)
        | Statement::DoWhileStatement(_)
        | Statement::ForStatement(_)
        | Statement::ForInStatement(_)
        | Statement::ForOfStatement(_)
        | Statement::TryStatement(_)
        | Statement::WithStatement(_)
        | Statement::LabeledStatement(_) => ProofStep::BranchHeader {
            stmt: stmt.span(),
            header: None,
            allow_header_tail: false,
        },
        _ => ProofStep::Continue(stmt.span()),
    }
}
