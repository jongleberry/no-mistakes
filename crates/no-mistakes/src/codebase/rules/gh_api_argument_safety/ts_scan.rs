//! Per-file TS/JS AST call inspection for `gh-api-argument-safety`.

use super::summary::extract::{static_str, unwrap_expr};
use super::summary::{LocalExpr, ResolvedCallee, WrapperResolver, WrapperSpec};
use super::ts_scan_args::{self, check_args, emit_unanalyzable, finding, match_configured_wrapper};
use super::ts_scan_consts::{self, ConstFacts};
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, Statement};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeSet, HashSet};
use std::path::Path;

pub(super) use ts_scan_args::TsScanCtx;

pub(super) fn scan_file(
    ctx: &TsScanCtx<'_>,
    resolver: &mut WrapperResolver<'_>,
    file: &Path,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let rel = relative_slash_path(ctx.root, file);
    let source = match ctx.sources.read_path(file) {
        Ok(src) => src,
        Err(err) => {
            emit_unanalyzable(ctx, &rel, 1, &format!("cannot read source ({err})"), diagnostics);
            return;
        }
    };
    let parsed = no_mistakes_ts_facts::ast::with_program(file, &source, |program, src| {
        let forwarded_offsets = resolver
            .summary_for(file)
            .map(|s| s.forwarded_body_offsets.clone())
            .unwrap_or_default();
        let consts = ts_scan_consts::collect_program_consts(program);
        let mut scanner = FileScanner {
            ctx,
            resolver,
            file,
            rel: &rel,
            source: src,
            consts,
            forwarded_offsets,
            shadows: vec![HashSet::new()],
            diagnostics,
        };
        scanner.visit_program(program);
    });
    if let Err(err) = parsed {
        diagnostics.unanalyzable(
            ctx.policy,
            finding(&rel, 1, "unanalyzable", format!("{rel}:1: cannot parse source ({err}).")),
        );
    }
}

struct FileScanner<'a, 'b, 'r> {
    ctx: &'a TsScanCtx<'a>,
    resolver: &'b mut WrapperResolver<'r>,
    file: &'a Path,
    rel: &'a str,
    source: &'a str,
    consts: ConstFacts,
    forwarded_offsets: BTreeSet<u32>,
    shadows: Vec<HashSet<String>>,
    diagnostics: &'b mut AnalysisDiagnostics,
}

impl FileScanner<'_, '_, '_> {
    fn is_shadowed(&self, name: &str) -> bool {
        self.shadows.iter().rev().any(|scope| scope.contains(name))
    }

    fn push_stmt_scope(&mut self, stmts: &[Statement<'_>]) -> ts_scan_consts::SavedConsts {
        let mut scope = HashSet::new();
        for stmt in stmts {
            if let Statement::VariableDeclaration(v) = stmt {
                for d in &v.declarations { collect_bound_names(&d.id, &mut scope); }
            }
        }
        let saved = self.consts.save_and_shadow(&scope);
        for stmt in stmts { ts_scan_consts::record_stmt_consts(stmt, &mut self.consts); }
        self.shadows.push(scope);
        saved
    }

    fn pop_stmt_scope(&mut self, saved: ts_scan_consts::SavedConsts) {
        self.shadows.pop();
        self.consts.restore(saved);
    }

    fn resolve_member_expr(&mut self, obj: &Expression<'_>, key: String) -> Option<ResolvedCallee> {
        let Expression::Identifier(id) = unwrap_expr(obj) else { return None };
        if self.is_shadowed(id.name.as_str()) { return None; }
        let local = LocalExpr::Member(Box::new(LocalExpr::Ident(id.name.to_string())), key);
        self.resolver.resolve_expr(self.file, &local, 0, &mut BTreeSet::new())
    }

    fn resolve_callee(&mut self, callee: &Expression<'_>) -> Option<WrapperSpec> {
        let resolved = match unwrap_expr(callee) {
            Expression::Identifier(id) if !self.is_shadowed(id.name.as_str()) => {
                self.resolver.resolve_local(self.file, id.name.as_str(), 0, &mut BTreeSet::new())
            }
            Expression::StaticMemberExpression(m) => {
                self.resolve_member_expr(&m.object, m.property.name.to_string())
            }
            Expression::ComputedMemberExpression(m) => {
                self.resolve_member_expr(&m.object, static_str(&m.expression)?)
            }
            _ => None,
        };
        match resolved { Some(ResolvedCallee::Spec(spec)) => Some(spec), _ => None }
    }
}

impl<'a> Visit<'a> for FileScanner<'_, '_, '_> {
    fn visit_function(&mut self, func: &oxc_ast::ast::Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        let mut scope = HashSet::new();
        for p in &func.params.items {
            collect_bound_names(&p.pattern, &mut scope);
        }
        let saved = self.consts.save_and_shadow(&scope);
        self.shadows.push(scope);
        walk::walk_function(self, func, flags);
        self.shadows.pop();
        self.consts.restore(saved);
    }

    fn visit_arrow_function_expression(&mut self, arrow: &oxc_ast::ast::ArrowFunctionExpression<'a>) {
        let mut scope = HashSet::new();
        for p in &arrow.params.items {
            collect_bound_names(&p.pattern, &mut scope);
        }
        let saved = self.consts.save_and_shadow(&scope);
        self.shadows.push(scope);
        walk::walk_arrow_function_expression(self, arrow);
        self.shadows.pop();
        self.consts.restore(saved);
    }

    fn visit_block_statement(&mut self, block: &oxc_ast::ast::BlockStatement<'a>) {
        let saved = self.push_stmt_scope(&block.body);
        walk::walk_block_statement(self, block);
        self.pop_stmt_scope(saved);
    }

    fn visit_function_body(&mut self, body: &oxc_ast::ast::FunctionBody<'a>) {
        let saved = self.push_stmt_scope(&body.statements);
        walk::walk_function_body(self, body);
        self.pop_stmt_scope(saved);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if !self.forwarded_offsets.contains(&call.span.start) {
            if let Some((spec, _has_unknown)) = self
                .resolve_callee(&call.callee)
                .map(|s| (s, false))
                .or_else(|| match_configured_wrapper(self.ctx, self.file, call))
            {
                check_args(self.ctx, super::ts_scan_args::CallArgsCheck { rel: self.rel, source: self.source, consts: &self.consts, call, spec, arg_offset: 0, apply_arr: None }, self.diagnostics);
            } else if let Expression::StaticMemberExpression(m) = unwrap_expr(&call.callee) {
                let method = m.property.name.as_str();
                if matches!(method, "call" | "apply") {
                    if let Some(spec) = self.resolve_callee(&m.object) {
                        if method == "call" {
                            check_args(self.ctx, super::ts_scan_args::CallArgsCheck { rel: self.rel, source: self.source, consts: &self.consts, call, spec, arg_offset: 1, apply_arr: None }, self.diagnostics);
                        } else if let Some(Expression::ArrayExpression(arr)) =
                            call.arguments.get(1).and_then(|a| a.as_expression()).map(unwrap_expr)
                        {
                            check_args(self.ctx, super::ts_scan_args::CallArgsCheck { rel: self.rel, source: self.source, consts: &self.consts, call, spec, arg_offset: 0, apply_arr: Some(arr) }, self.diagnostics);
                        }
                    }
                }
            }
        }
        walk::walk_call_expression(self, call);
    }
}

fn collect_bound_names(pat: &BindingPattern<'_>, out: &mut HashSet<String>) {
    match pat {
        BindingPattern::BindingIdentifier(id) => { out.insert(id.name.to_string()); }
        BindingPattern::ObjectPattern(obj) => {
            for p in &obj.properties { collect_bound_names(&p.value, out); }
            if let Some(rest) = &obj.rest { collect_bound_names(&rest.argument, out); }
        }
        BindingPattern::ArrayPattern(arr) => {
            for elem in arr.elements.iter().filter_map(|e| e.as_binding_pattern()) {
                collect_bound_names(elem, out);
            }
            if let Some(rest) = &arr.rest { collect_bound_names(&rest.argument, out); }
        }
        BindingPattern::AssignmentPattern(a) => collect_bound_names(&a.left, out),
    }
}
