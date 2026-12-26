use super::{BindingPattern, HashMap, HashSet, SymbolId};
use oxc_ast::ast::FormalParameters;

#[derive(Default)]
pub(super) struct Helpers {
    params: HashMap<(SymbolId, usize), SymbolId>,
    pub(super) calls: Vec<(SymbolId, usize, SymbolId)>,
}

impl Helpers {
    pub(super) fn register(&mut self, id: SymbolId, params: &FormalParameters<'_>) {
        for (index, param) in params.items.iter().enumerate() {
            if let BindingPattern::BindingIdentifier(binding) = &param.pattern {
                if let Some(symbol) = binding.symbol_id.get() {
                    self.params.insert((id, index), symbol);
                }
            }
        }
    }

    // Link after the walk so hoisted functions work too. A read-only helper
    // never seeds a write, even when it receives the whole fixture object.
    pub(super) fn connect(self, aliases: &mut HashMap<SymbolId, Vec<SymbolId>>) {
        for (callee, index, source) in self.calls {
            let mut pending = vec![callee];
            let mut seen = HashSet::new();
            while let Some(id) = pending.pop() {
                if !seen.insert(id) {
                    continue;
                }
                if let Some(param) = self.params.get(&(id, index)) {
                    aliases.entry(*param).or_default().push(source);
                } else if let Some(parents) = aliases.get(&id) {
                    pending.extend(parents);
                }
            }
        }
    }
}
