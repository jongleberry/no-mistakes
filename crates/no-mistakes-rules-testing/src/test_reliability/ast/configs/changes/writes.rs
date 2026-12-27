use super::super::super::Collector;
use super::super::choices::Choice;
use super::super::constants::SymbolWrites;
use super::super::member_path::AliasTargets;
use super::WriteEffect;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_semantic::SymbolId;
use rustc_hash::FxHashMap;

const MAX_GUARDED_PER_PROP: usize = 16;

struct ScannedSymbol<'ast> {
    own_any_write: bool,
    own_real_write: bool,
    opaque_before: Option<u32>,
    earliest_write: Option<u32>,
    direct_writes: Vec<(u32, &'ast str)>,
    guarded_writes: Vec<(u32, &'ast str, Choice<'ast>)>,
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
    pub(super) fn ensure_symbol_writes(&self, symbol: SymbolId) {
        if self.read_constants.has_symbol_writes(symbol) {
            return;
        }
        let mut state = WriteSearch::default();
        self.tarjan_writes(symbol, &mut state);
    }

    fn scan_symbol(&self, symbol: SymbolId) -> ScannedSymbol<'ast> {
        self.read_constants.record_write_scan();
        let scope = self.bindings.semantic.scoping();
        let symbol_scope = scope.symbol_scope_id(symbol);
        let (mut own_any_write, mut own_real_write) = (false, false);
        let mut opaque_before: Option<u32> = None;
        let mut earliest_write: Option<u32> = None;
        let mut direct_map: FxHashMap<&'ast str, u32> = FxHashMap::default();
        let mut guarded_map: FxHashMap<&'ast str, Vec<(u32, Choice<'ast>)>> = FxHashMap::default();
        let mut targets = AliasTargets::default();
        let is_primitive = !scope.symbol_is_mutated(symbol)
            && self
                .bindings
                .any_var_initializer(symbol)
                .is_some_and(|init| self.is_definitely_primitive(init));
        for reference in scope.get_resolved_references(symbol) {
            let ref_scope = reference.scope_id();
            let same_scope = ref_scope == symbol_scope;
            let in_nested_fn = !same_scope
                && scope
                    .scope_ancestors(ref_scope)
                    .take_while(|&id| id != symbol_scope)
                    .any(|id| scope.scope_flags(id).is_function());
            if let Some((write_end, unconditional, effect)) =
                self.classify_write(symbol, reference.node_id(), in_nested_fn, is_primitive)
            {
                own_any_write = true;
                own_real_write |= !matches!(effect, WriteEffect::ArraySpread);
                let bound = if unconditional { write_end } else { 0 };
                earliest_write = Some(earliest_write.map_or(bound, |prev| prev.min(bound)));
                match effect {
                    WriteEffect::Opaque | WriteEffect::ArraySpread => {
                        opaque_before = Some(opaque_before.map_or(bound, |prev| prev.min(bound)));
                    }
                    WriteEffect::Invalidates(prop) => {
                        direct_map
                            .entry(prop)
                            .and_modify(|prev| *prev = (*prev).min(bound))
                            .or_insert(bound);
                    }
                    WriteEffect::GuardedInvalidates(prop, choice) => {
                        if direct_map.get(prop).is_some_and(|&d| d <= write_end) {
                            continue;
                        }
                        let list = guarded_map.entry(prop).or_default();
                        if let Some((prev, _)) = list.iter_mut().find(|(_, c)| {
                            c.taken == choice.taken && std::ptr::eq(c.test, choice.test)
                        }) {
                            *prev = (*prev).min(write_end);
                        } else if list.len() >= MAX_GUARDED_PER_PROP {
                            let min_end =
                                list.drain(..).map(|(end, _)| end).fold(write_end, u32::min);
                            direct_map
                                .entry(prop)
                                .and_modify(|prev| *prev = (*prev).min(min_end))
                                .or_insert(min_end);
                        } else {
                            list.push((write_end, choice));
                        }
                    }
                    WriteEffect::NarrowOther => {}
                }
            }
            self.push_alias_targets(symbol, reference.node_id(), is_primitive, &mut targets);
        }
        if let Some(Expression::Identifier(src)) = self
            .bindings
            .any_var_initializer(symbol)
            .map(unwrap_ts_wrappers)
        {
            if let Some(src_sym) = self.bindings.symbol(src) {
                targets.push(src_sym);
            }
        }
        let guarded_writes = guarded_map
            .into_iter()
            .flat_map(|(prop, entries)| entries.into_iter().map(move |(end, c)| (end, prop, c)))
            .collect();
        ScannedSymbol {
            own_any_write,
            own_real_write,
            opaque_before,
            earliest_write,
            direct_writes: direct_map
                .into_iter()
                .map(|(prop, end)| (end, prop))
                .collect(),
            guarded_writes,
            neighbors: targets.into_vec(),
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
            if self.read_constants.has_symbol_writes(next) {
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
        let (mut ext_mutated, mut ext_real) = (false, false);
        for (_, info) in &component {
            for &next in &info.neighbors {
                let (any, real) = self.read_constants.with_symbol_writes(next, |w| {
                    w.map_or((false, false), |w| (w.any_write, w.non_spread_write))
                });
                ext_mutated |= any;
                ext_real |= real;
            }
        }
        let mutated_count = component.iter().filter(|(_, i)| i.own_any_write).count();
        let real_count = component.iter().filter(|(_, i)| i.own_real_write).count();
        for (member, info) in component {
            let alias_mutated = ext_mutated || mutated_count > usize::from(info.own_any_write);
            let any_write = info.own_any_write || alias_mutated;
            let non_spread_write =
                info.own_real_write || ext_real || real_count > usize::from(info.own_real_write);
            self.read_constants.insert_symbol_writes(
                member,
                SymbolWrites {
                    any_write,
                    non_spread_write,
                    alias_mutated,
                    opaque_before: info.opaque_before,
                    earliest_write: info.earliest_write,
                    direct_writes: info.direct_writes,
                    guarded_writes: info.guarded_writes,
                },
            );
        }
    }
}
