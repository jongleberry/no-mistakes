use super::vite::DefaultExport;
use super::vite_bindings::RemixBindings;
use super::vite_walk::{collect_binding_ids, MutationCollector, RefCollector};
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Declaration, Expression, Function, Program, Statement, VariableDeclaration};
use oxc_ast_visit::Visit;
use oxc_semantic::{ScopeFlags, Scoping, SymbolId};

pub(super) struct ReachGraph<'a> {
    pub(super) scoping: &'a Scoping,
    pub(super) bindings: &'a RemixBindings,
    edges: FxHashMap<SymbolId, (FxHashSet<SymbolId>, bool)>,
}

impl<'a> ReachGraph<'a> {
    pub(super) fn build(
        program: &'a Program<'a>,
        scoping: &'a Scoping,
        bindings: &'a RemixBindings,
    ) -> Self {
        let mut graph = Self {
            scoping,
            bindings,
            edges: FxHashMap::default(),
        };
        for stmt in &program.body {
            match stmt {
                Statement::VariableDeclaration(d) => graph.add_var_decl(d),
                Statement::FunctionDeclaration(f) => graph.add_fn_decl(f),
                Statement::ExportDeclaration(e) => match &e.declaration {
                    Declaration::VariableDeclaration(d) => graph.add_var_decl(d),
                    Declaration::FunctionDeclaration(f) => graph.add_fn_decl(f),
                    _ => {}
                },
                Statement::ExportDefaultDeclaration(_) => {}
                other => {
                    let mut m = MutationCollector { graph: &mut graph };
                    m.visit_statement(other);
                }
            }
        }
        graph
    }

    fn add_var_decl(&mut self, d: &VariableDeclaration<'a>) {
        for item in &d.declarations {
            let Some(init) = &item.init else {
                continue;
            };
            let ids = collect_binding_ids(&item.id);
            if ids.is_empty() {
                continue;
            }
            let (refs, hit) = self.collect_expr(init);
            for id in ids {
                self.add_edges(id, &refs, hit);
            }
        }
    }

    fn add_fn_decl(&mut self, f: &Function<'a>) {
        if let Some(id) = f.id.as_ref().and_then(|b| b.symbol_id.get()) {
            let mut c = RefCollector::new(self.scoping, &self.bindings.namespaces);
            c.visit_function(f, ScopeFlags::empty());
            self.add_edges(id, &c.refs, c.hit_ns);
        }
    }

    pub(super) fn expr_reaches_remix(&self, expr: &Expression<'_>) -> bool {
        let (refs, hit) = self.collect_expr(expr);
        self.reaches(refs, hit)
    }

    pub(super) fn default_reaches_remix(&self, default: &DefaultExport<'_>) -> bool {
        let mut c = RefCollector::new(self.scoping, &self.bindings.namespaces);
        match default {
            DefaultExport::Expr(e) => c.visit_expression(e),
            DefaultExport::Func(f) => c.visit_function(f, ScopeFlags::empty()),
        }
        self.reaches(c.refs, c.hit_ns)
    }

    pub(super) fn collect_expr(&self, expr: &Expression<'_>) -> (FxHashSet<SymbolId>, bool) {
        let mut c = RefCollector::new(self.scoping, &self.bindings.namespaces);
        c.visit_expression(expr);
        (c.refs, c.hit_ns)
    }

    pub(super) fn add_edges(&mut self, from: SymbolId, refs: &FxHashSet<SymbolId>, hit: bool) {
        let entry = self.edges.entry(from).or_default();
        entry.0.extend(refs.iter().copied());
        entry.1 |= hit;
    }

    fn reaches(&self, seeds: FxHashSet<SymbolId>, hit: bool) -> bool {
        if hit {
            return true;
        }
        let mut seen = FxHashSet::default();
        let mut stack: Vec<SymbolId> = seeds.into_iter().collect();
        while let Some(sym) = stack.pop() {
            if self.bindings.named.contains(&sym) {
                return true;
            }
            if !seen.insert(sym) {
                continue;
            }
            if let Some((next, next_hit)) = self.edges.get(&sym) {
                if *next_hit {
                    return true;
                }
                stack.extend(next.iter().copied());
            }
        }
        false
    }
}
