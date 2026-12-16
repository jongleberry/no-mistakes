use oxc_ast::ast::{Program, Statement};
use oxc_ast_visit::{walk, Visit};
use rustc_hash::FxHashSet;
use std::collections::{BTreeMap, BTreeSet};

mod dominance;
mod expr;
mod proof;
use dominance::has_dominated_positive_hit;
pub use expr::is_ts_or_js_source;
use expr::{collect_value_import_bindings, imported_property_var_decl};

pub type CandidateLines<'a> = BTreeMap<u32, Vec<&'a BTreeMap<u32, u64>>>;

pub fn reconciled_lines<'a>(
    program: &'a Program<'a>,
    source: &str,
    candidates: &CandidateLines<'_>,
) -> BTreeSet<u32> {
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
        candidates,
        reconciled: BTreeSet::new(),
    };
    visitor.visit_program(program);
    visitor.reconciled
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
