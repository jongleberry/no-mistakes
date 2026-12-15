use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_rules_quality::coverage_patch::PatchCoverage;
use oxc_ast::ast::Statement;
use oxc_ast_visit::{walk, Visit};
use rustc_hash::FxHashSet;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod dominance;
mod expr;
mod proof;
use dominance::has_dominated_positive_hit;
use expr::{collect_value_import_bindings, imported_property_var_decl, is_ts_or_js_source};

pub fn reconciled_lines<S: RuleSources>(
    root: &Path,
    file: &str,
    added: &BTreeSet<u32>,
    coverage: &PatchCoverage,
    sources: &S,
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
    no_mistakes_ts_facts::ast::with_program_observed(
        &path,
        source,
        || {},
        |program, source| {
            let import_bindings = collect_value_import_bindings(program);
            if import_bindings.is_empty() {
                return BTreeSet::new();
            }
            let semantic = oxc_semantic::SemanticBuilder::new().build(program).semantic;
            let imports = import_bindings
                .into_iter()
                .filter_map(|binding| binding.symbol_id.get())
                .collect::<FxHashSet<_>>();
            let starts = super::executable::line_starts(source);
            let mut visitor = Reconciler {
                semantic: &semantic,
                imports: &imports,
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
    semantic: &'c oxc_semantic::Semantic<'a>,
    imports: &'c FxHashSet<oxc_semantic::SymbolId>,
    source: &'c str,
    line_starts: &'c [usize],
    candidates: &'c BTreeMap<u32, Vec<&'c BTreeMap<u32, u64>>>,
    reconciled: BTreeSet<u32>,
}

impl<'a> Reconciler<'a, '_> {
    fn inspect_statement_list(&mut self, stmts: &[Statement<'a>]) {
        for (i, stmt) in stmts.iter().enumerate() {
            let Some(var_decl) = imported_property_var_decl(stmt, self.semantic, self.imports)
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
}

impl<'a> Visit<'a> for Reconciler<'a, '_> {
    fn visit_statements(&mut self, stmts: &oxc_allocator::Vec<'a, Statement<'a>>) {
        self.inspect_statement_list(stmts);
        walk::walk_statements(self, stmts);
    }
}

#[cfg(test)]
#[path = "v8_reconcile_tests.rs"]
mod tests;
