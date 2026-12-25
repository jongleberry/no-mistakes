use super::eval::{BindingLookup, InitMethod};
use super::memo_eval::MemoEval;
use super::semantic_collect::CollectedFacts;
use super::{ConstRequestUrl, FetchMethodEnv};
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use oxc_ast::ast::{IdentifierReference, Program};
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_syntax::reference::ReferenceId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ConstValue {
    String(String),
    Options(InitMethod),
    Request {
        url: Option<ConstRequestUrl>,
        method: Option<String>,
    },
}

#[derive(Default)]
pub(super) struct ScopeIndex {
    bound_globals: FxHashSet<ReferenceId>,
    const_symbols: Vec<ConstValue>,
    ref_to_const: FxHashMap<ReferenceId, u32>,
    possible_request_refs: FxHashSet<ReferenceId>,
}

impl ScopeIndex {
    pub(super) fn build(
        program: &Program<'_>,
        source: &str,
        caller_semantic: Option<&Semantic<'_>>,
    ) -> Self {
        let built;
        let semantic = match caller_semantic {
            Some(semantic) => semantic,
            None => {
                built = SemanticBuilder::new().with_build_nodes(true).build(program);
                &built.semantic
            }
        };
        let scoping = semantic.scoping();
        let collected = CollectedFacts::collect(program, scoping);
        let mut bound_globals = fx_set();
        for sym in scoping.symbol_ids() {
            if is_tracked_global(scoping.symbol_name(sym)) {
                bound_globals.extend(scoping.get_resolved_reference_ids(sym).iter().copied());
            }
        }
        let mut possible_request_refs = fx_set();
        for &sym in &collected.possible_request_symbols {
            possible_request_refs.extend(scoping.get_resolved_reference_ids(sym).iter().copied());
        }
        let mut evaluator = MemoEval::new(source, semantic, &collected);
        let mut const_symbols = Vec::new();
        let mut ref_to_const = fx_map();
        for sym in scoping.symbol_ids() {
            let refs = scoping.get_resolved_reference_ids(sym);
            if refs.is_empty() || evaluator.const_decl_info(sym).is_none() {
                continue;
            }
            if let Some(value) = evaluator.eval_symbol(sym) {
                let idx = const_symbols.len() as u32;
                const_symbols.push(value);
                for &ref_id in refs {
                    ref_to_const.insert(ref_id, idx);
                }
            }
        }
        Self {
            bound_globals,
            const_symbols,
            ref_to_const,
            possible_request_refs,
        }
    }

    pub(super) fn is_bound(&self, ref_id: ReferenceId) -> bool {
        self.bound_globals.contains(&ref_id)
    }

    pub(super) fn const_value(&self, ref_id: ReferenceId) -> Option<&ConstValue> {
        let &idx = self.ref_to_const.get(&ref_id)?;
        self.const_symbols.get(idx as usize)
    }

    pub(super) fn is_possible_request(&self, ref_id: ReferenceId) -> bool {
        self.possible_request_refs.contains(&ref_id)
    }
}

fn is_tracked_global(name: &str) -> bool {
    matches!(
        name,
        "undefined"
            | "Request"
            | "RequestInfo"
            | "URL"
            | "location"
            | "window"
            | "self"
            | "global"
            | "globalThis"
    )
}

pub(super) struct EnvLookup<'e, 'p, 'a>(pub(super) &'e FetchMethodEnv<'p, 'a>);

impl BindingLookup for EnvLookup<'_, '_, '_> {
    fn is_bound(&mut self, ident: &IdentifierReference<'_>) -> bool {
        let Some(index) = self.0.scope_index() else {
            return false;
        };
        ident.reference_id.get().is_some_and(|r| index.is_bound(r))
    }

    fn resolve_const(&mut self, ident: &IdentifierReference<'_>) -> Option<ConstValue> {
        let index = self.0.scope_index()?;
        index.const_value(ident.reference_id.get()?).cloned()
    }

    fn is_possible_request(&mut self, ident: &IdentifierReference<'_>) -> bool {
        let Some(index) = self.0.scope_index() else {
            return false;
        };
        ident
            .reference_id
            .get()
            .is_some_and(|r| index.is_possible_request(r))
    }
}
