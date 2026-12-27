use super::super::super::super::Collector;
use super::super::super::constants::SymbolWrites;
use super::super::super::member_path::{AliasTargets, WriteNode};
use super::ScannedSymbol;
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use rustc_hash::FxHashMap;

#[derive(Default)]
pub(super) struct WriteSearch<'ast> {
    next_index: usize,
    indices: FxHashMap<WriteNode, usize>,
    stack: Vec<WriteNode>,
    scanned: FxHashMap<WriteNode, ScannedSymbol<'ast>>,
}

impl<'ast> Collector<'_, 'ast> {
    fn has_node_writes(&self, node: WriteNode) -> bool {
        match node {
            WriteNode::Symbol(sym) => self.read_constants.has_symbol_writes(sym),
            WriteNode::Decl(id) => self.read_constants.fn_cache.has_decl_writes(id),
        }
    }

    fn node_write_flags(&self, node: WriteNode) -> (bool, bool) {
        match node {
            WriteNode::Symbol(sym) => self.read_constants.with_symbol_writes(sym, |w| {
                w.map_or((false, false), |w| (w.any_write, w.non_spread_write))
            }),
            WriteNode::Decl(id) => self.read_constants.fn_cache.get_decl_writes(id),
        }
    }

    fn scan_node(&self, node: WriteNode) -> ScannedSymbol<'ast> {
        match node {
            WriteNode::Symbol(sym) => self.scan_symbol(sym),
            WriteNode::Decl(id) => self.scan_decl(id),
        }
    }

    fn scan_decl(&self, decl_id: NodeId) -> ScannedSymbol<'ast> {
        let mut targets = AliasTargets::default();
        if let AstKind::VariableDeclarator(decl) = self.bindings.semantic.nodes().kind(decl_id) {
            for bid in decl.id.get_binding_identifiers() {
                self.read_constants.fn_cache.record_alias_binding_visit();
                if let Some(target) = bid.symbol_id.get() {
                    targets.push(WriteNode::Symbol(target));
                }
            }
        }
        ScannedSymbol {
            own_any_write: false,
            own_real_write: false,
            opaque_before: None,
            earliest_write: None,
            direct_writes: Vec::new(),
            guarded_writes: Vec::new(),
            neighbors: targets.into_vec(),
        }
    }

    pub(super) fn tarjan_writes(&self, node: WriteNode, state: &mut WriteSearch<'ast>) -> usize {
        let index = state.next_index;
        state.next_index += 1;
        state.indices.insert(node, index);
        state.stack.push(node);
        let mut lowlink = index;
        let scanned = self.scan_node(node);
        for &next in &scanned.neighbors {
            if self.has_node_writes(next) {
                continue;
            }
            if let Some(&next_index) = state.indices.get(&next) {
                lowlink = lowlink.min(next_index);
            } else {
                lowlink = lowlink.min(self.tarjan_writes(next, state));
            }
        }
        state.scanned.insert(node, scanned);
        if lowlink == index {
            self.finalize_scc(node, state);
        }
        lowlink
    }

    fn finalize_scc(&self, root: WriteNode, state: &mut WriteSearch<'ast>) {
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
                let (any, real) = self.node_write_flags(next);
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
            match member {
                WriteNode::Symbol(sym) => self.read_constants.insert_symbol_writes(
                    sym,
                    SymbolWrites {
                        any_write,
                        non_spread_write,
                        alias_mutated,
                        opaque_before: info.opaque_before,
                        earliest_write: info.earliest_write,
                        direct_writes: info.direct_writes,
                        guarded_writes: info.guarded_writes,
                    },
                ),
                WriteNode::Decl(decl_id) => self
                    .read_constants
                    .fn_cache
                    .insert_decl_writes(decl_id, (any_write, non_spread_write)),
            }
        }
    }
}
