use super::super::super::Collector;
use super::super::constants::SymbolWrites;
use super::WriteEffect;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_semantic::SymbolId;
use rustc_hash::FxHashMap;

struct ScannedSymbol<'ast> {
    own_any_write: bool,
    opaque_before: Option<u32>,
    direct_writes: Vec<(u32, &'ast str)>,
    neighbors: Vec<SymbolId>,
}

#[derive(Default)]
struct WriteSearch<'ast> {
    next_index: usize,
    indices: FxHashMap<SymbolId, usize>,
    stack: Vec<SymbolId>,
    scanned: FxHashMap<SymbolId, ScannedSymbol<'ast>>,
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn symbol_writes(&self, symbol: SymbolId) -> SymbolWrites<'ast> {
        if let Some(cached) = self.read_constants.get_symbol_writes(symbol) {
            return cached;
        }
        let mut state = WriteSearch::default();
        self.tarjan_writes(symbol, &mut state);
        self.read_constants
            .get_symbol_writes(symbol)
            .unwrap_or_default()
    }

    fn scan_symbol(&self, symbol: SymbolId) -> ScannedSymbol<'ast> {
        self.read_constants.record_write_scan();
        let scope = self.bindings.semantic.scoping();
        let symbol_scope = scope.symbol_scope_id(symbol);
        let mut own_any_write = false;
        let mut opaque_before: Option<u32> = None;
        let mut direct_map: FxHashMap<&'ast str, u32> = FxHashMap::default();
        let mut neighbors = Vec::new();
        for reference in scope.get_resolved_references(symbol) {
            let ref_scope = reference.scope_id();
            let same_scope = ref_scope == symbol_scope;
            let in_nested_fn = !same_scope
                && scope
                    .scope_ancestors(ref_scope)
                    .take_while(|&id| id != symbol_scope)
                    .any(|id| scope.scope_flags(id).is_function());
            if let Some((write_end, unconditional, effect)) =
                self.classify_write(reference.node_id(), same_scope, in_nested_fn)
            {
                own_any_write = true;
                let bound = if unconditional { write_end } else { 0 };
                match effect {
                    WriteEffect::Opaque => {
                        opaque_before = Some(opaque_before.map_or(bound, |prev| prev.min(bound)));
                    }
                    WriteEffect::Invalidates(prop) => {
                        direct_map
                            .entry(prop)
                            .and_modify(|prev| *prev = (*prev).min(bound))
                            .or_insert(bound);
                    }
                    WriteEffect::NarrowOther => {}
                }
            }
            if let Some(alias_sym) = self.alias_target(reference.node_id()) {
                neighbors.push(alias_sym);
            }
        }
        if let Some(Expression::Identifier(src)) = self
            .bindings
            .any_var_initializer(symbol)
            .map(unwrap_ts_wrappers)
        {
            if let Some(src_sym) = self.bindings.symbol(src) {
                neighbors.push(src_sym);
            }
        }
        ScannedSymbol {
            own_any_write,
            opaque_before,
            direct_writes: direct_map
                .into_iter()
                .map(|(prop, end)| (end, prop))
                .collect(),
            neighbors,
        }
    }

    fn tarjan_writes(&self, symbol: SymbolId, state: &mut WriteSearch<'ast>) -> usize {
        let index = state.next_index;
        state.next_index += 1;
        state.indices.insert(symbol, index);
        state.stack.push(symbol);
        let mut lowlink = index;
        let scanned = self.scan_symbol(symbol);
        for &next in &scanned.neighbors {
            if self.read_constants.get_symbol_writes(next).is_some() {
                continue;
            }
            if let Some(&next_index) = state.indices.get(&next) {
                lowlink = lowlink.min(next_index);
            } else {
                lowlink = lowlink.min(self.tarjan_writes(next, state));
            }
        }
        state.scanned.insert(symbol, scanned);
        if lowlink == index {
            self.finalize_scc(symbol, state);
        }
        lowlink
    }

    fn finalize_scc(&self, root: SymbolId, state: &mut WriteSearch<'ast>) {
        let mut component = Vec::new();
        while let Some(member) = state.stack.pop() {
            if let Some(info) = state.scanned.remove(&member) {
                component.push((member, info));
            }
            if member == root {
                break;
            }
        }
        let ext_mutated = component.iter().any(|(_, info)| {
            info.neighbors.iter().any(|&next| {
                self.read_constants
                    .get_symbol_writes(next)
                    .is_some_and(|writes| writes.any_write)
            })
        });
        let mutated_count = component
            .iter()
            .filter(|(_, info)| info.own_any_write)
            .count();
        for (member, info) in component {
            let alias_mutated = ext_mutated || mutated_count > usize::from(info.own_any_write);
            let any_write = info.own_any_write || alias_mutated;
            self.read_constants.insert_symbol_writes(
                member,
                SymbolWrites {
                    any_write,
                    alias_mutated,
                    opaque_before: info.opaque_before,
                    direct_writes: info.direct_writes,
                },
            );
        }
    }
}
