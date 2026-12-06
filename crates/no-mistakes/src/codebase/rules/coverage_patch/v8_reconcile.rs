use crate::codebase::ts_source::SourceStore;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rules_quality::coverage_patch::PatchCoverage;
use oxc_ast::ast::{
    ArrowFunctionExpression, CatchClause, ForInStatement, ForOfStatement, ForStatement,
    ForStatementInit, ForStatementLeft, Function, Statement, VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

mod dominance;
mod expr;
mod proof;
use dominance::has_dominated_positive_hit;
use expr::{
    collect_block_decls, collect_param_names, collect_pattern_names, collect_value_imports,
    collect_var_decl_names, imported_property_var_decl, is_ts_or_js_source,
};

pub(super) fn reconciled_lines(
    root: &Path,
    file: &str,
    added: &BTreeSet<u32>,
    coverage: &PatchCoverage,
    sources: &SourceStore,
) -> BTreeSet<u32> {
    let candidates = coverage.shards_omitting_zero_lines(file, added);
    if candidates.is_empty() {
        return BTreeSet::new();
    }
    let path = RepoPath::resolve_os_path(root, file);
    if !is_ts_or_js_source(&path) {
        return BTreeSet::new();
    }
    let Ok(source) = sources.read_path(&path) else {
        return BTreeSet::new();
    };
    crate::ast::with_program_observed(
        &path,
        source,
        || {},
        |program, source| {
            let imports = collect_value_imports(program);
            if imports.is_empty() {
                return BTreeSet::new();
            }
            let starts = super::executable::line_starts(source);
            let mut visitor = Reconciler {
                imports,
                scopes: Vec::new(),
                source,
                line_starts: &starts,
                candidates: &candidates,
                reconciled: BTreeSet::new(),
            };
            visitor.visit_program(program);
            visitor.reconciled
        },
    )
    .unwrap_or_default()
}

struct Reconciler<'a, 'c> {
    imports: HashSet<&'a str>,
    scopes: Vec<HashSet<&'a str>>,
    source: &'c str,
    line_starts: &'c [usize],
    candidates: &'c BTreeMap<u32, Vec<&'c BTreeMap<u32, u64>>>,
    reconciled: BTreeSet<u32>,
}

impl<'a> Reconciler<'a, '_> {
    fn inspect_statement_list(&mut self, stmts: &[Statement<'a>]) {
        for (i, stmt) in stmts.iter().enumerate() {
            let Some(var_decl) = imported_property_var_decl(stmt, &self.imports, &self.scopes)
            else {
                continue;
            };
            let (decl_start, decl_end) =
                super::executable::span_lines(self.line_starts, var_decl.span);
            for (&line, shards) in self.candidates.range(decl_start..=decl_end) {
                if has_dominated_positive_hit(
                    &stmts[i + 1..],
                    decl_end,
                    shards,
                    self.source,
                    self.line_starts,
                ) {
                    self.reconciled.insert(line);
                }
            }
        }
    }

    fn with_var_decl_scope(
        &mut self,
        var_decl: Option<&VariableDeclaration<'a>>,
        f: impl FnOnce(&mut Self),
    ) {
        let mut scope = HashSet::new();
        if let Some(decl) = var_decl {
            collect_var_decl_names(decl, &mut scope);
        }
        self.scopes.push(scope);
        f(self);
        self.scopes.pop();
    }
}

impl<'a> Visit<'a> for Reconciler<'a, '_> {
    fn visit_statements(&mut self, stmts: &oxc_allocator::Vec<'a, Statement<'a>>) {
        let mut scope = HashSet::new();
        collect_block_decls(stmts, &mut scope);
        self.scopes.push(scope);
        self.inspect_statement_list(stmts);
        walk::walk_statements(self, stmts);
        self.scopes.pop();
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: ScopeFlags) {
        let mut scope = HashSet::new();
        if let Some(id) = &func.id {
            scope.insert(id.name.as_str());
        }
        collect_param_names(&func.params, &mut scope);
        self.scopes.push(scope);
        walk::walk_function(self, func, flags);
        self.scopes.pop();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let mut scope = HashSet::new();
        collect_param_names(&arrow.params, &mut scope);
        self.scopes.push(scope);
        walk::walk_arrow_function_expression(self, arrow);
        self.scopes.pop();
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        let mut scope = HashSet::new();
        if let Some(param) = &clause.param {
            collect_pattern_names(&param.pattern, &mut scope);
        }
        self.scopes.push(scope);
        walk::walk_catch_clause(self, clause);
        self.scopes.pop();
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        let decl = match &stmt.init {
            Some(ForStatementInit::VariableDeclaration(decl)) => Some(decl.as_ref()),
            _ => None,
        };
        self.with_var_decl_scope(decl, |this| walk::walk_for_statement(this, stmt));
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        let decl = match &stmt.left {
            ForStatementLeft::VariableDeclaration(decl) => Some(decl.as_ref()),
            _ => None,
        };
        self.with_var_decl_scope(decl, |this| walk::walk_for_in_statement(this, stmt));
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        let decl = match &stmt.left {
            ForStatementLeft::VariableDeclaration(decl) => Some(decl.as_ref()),
            _ => None,
        };
        self.with_var_decl_scope(decl, |this| walk::walk_for_of_statement(this, stmt));
    }
}

#[cfg(test)]
#[path = "v8_reconcile_tests.rs"]
mod tests;
