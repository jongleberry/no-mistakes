use super::env::ConstValue;
use super::eval::{eval_init_expr, eval_request_new_method, BindingLookup, InitMethod};
use super::eval_values::{eval_static_string, is_global_request_new};
use super::request_url::extract_const_request_url;
use super::semantic_collect::CollectedFacts;
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, IdentifierReference, VariableDeclarationKind};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_syntax::symbol::SymbolId;

pub(super) struct MemoEval<'a, 's, 'r> {
    source: &'r str,
    semantic: &'s Semantic<'a>,
    collected: &'r CollectedFacts,
    memo: FxHashMap<SymbolId, Option<ConstValue>>,
    visiting: FxHashSet<SymbolId>,
}

impl<'a, 's, 'r> MemoEval<'a, 's, 'r> {
    pub(super) fn new(
        source: &'r str,
        semantic: &'s Semantic<'a>,
        collected: &'r CollectedFacts,
    ) -> Self {
        Self {
            source,
            semantic,
            collected,
            memo: fx_map(),
            visiting: fx_set(),
        }
    }

    pub(super) fn const_decl_info(&self, sym: SymbolId) -> Option<(&'a Expression<'a>, bool)> {
        let nodes = self.semantic.nodes();
        let node_id = self.semantic.scoping().symbol_declaration(sym);
        let AstKind::VariableDeclarator(decl) = nodes.kind(node_id) else {
            return None;
        };
        if decl
            .id
            .get_binding_identifier()
            .and_then(|b| b.symbol_id.get())
            != Some(sym)
        {
            return None;
        }
        let init = decl.init.as_ref()?;
        let AstKind::VariableDeclaration(var_decl) = nodes.parent_kind(node_id) else {
            return None;
        };
        if var_decl.kind != VariableDeclarationKind::Const || var_decl.declare {
            return None;
        }
        let var_decl_id = nodes.parent_id(node_id);
        let exported = matches!(
            nodes.parent_kind(var_decl_id),
            AstKind::ExportDeclaration(_)
        );
        Some((init, exported))
    }

    fn is_unescaped_const(&self, sym: SymbolId, exported: bool) -> bool {
        if exported {
            return false;
        }
        let scoping = self.semantic.scoping();
        scoping
            .get_resolved_reference_ids(sym)
            .iter()
            .all(|&ref_id| {
                let reference = scoping.get_reference(ref_id);
                !(reference.is_read() || reference.is_write())
                    || self.collected.safe_refs.contains(&ref_id)
            })
    }

    pub(super) fn eval_symbol(&mut self, sym: SymbolId) -> Option<ConstValue> {
        if let Some(cached) = self.memo.get(&sym) {
            return cached.clone();
        }
        let (init, exported) = self.const_decl_info(sym)?;
        if !self.visiting.insert(sym) {
            return None;
        }
        let unescaped = self.is_unescaped_const(sym, exported);
        let value = self.evaluate_decl(init, unescaped);
        self.visiting.remove(&sym);
        self.memo.insert(sym, value.clone());
        value
    }

    fn evaluate_decl(&mut self, init: &Expression<'_>, unescaped: bool) -> Option<ConstValue> {
        if let Some(text) = eval_static_string(init, self, 0) {
            return Some(ConstValue::String(text));
        }
        let unwrapped = unwrap_ts_wrappers(init);
        if let Expression::NewExpression(new_expr) = unwrapped {
            if is_global_request_new(new_expr, self) {
                if !unescaped {
                    return Some(ConstValue::Request {
                        url: None,
                        method: None,
                    });
                }
                let url = extract_const_request_url(new_expr, self.source, self);
                let method = eval_request_new_method(new_expr, self, 0);
                return Some(ConstValue::Request { url, method });
            }
        }
        if !unescaped {
            return None;
        }
        match eval_init_expr(unwrapped, self, 0) {
            InitMethod::Unknown => None,
            known_or_absent => Some(ConstValue::Options(known_or_absent)),
        }
    }
}

impl BindingLookup for MemoEval<'_, '_, '_> {
    fn is_bound(&mut self, ident: &IdentifierReference<'_>) -> bool {
        ident
            .reference_id
            .get()
            .and_then(|r| self.semantic.scoping().get_reference(r).symbol_id())
            .is_some()
    }

    fn resolve_const(&mut self, ident: &IdentifierReference<'_>) -> Option<ConstValue> {
        let sym = self
            .semantic
            .scoping()
            .get_reference(ident.reference_id.get()?)
            .symbol_id()?;
        self.eval_symbol(sym)
    }

    fn is_possible_request(&mut self, ident: &IdentifierReference<'_>) -> bool {
        ident
            .reference_id
            .get()
            .and_then(|r| self.semantic.scoping().get_reference(r).symbol_id())
            .is_some_and(|sym| self.collected.possible_request_symbols.contains(&sym))
    }
}
