use super::eval::{eval_init_expr, eval_request_new_method, BindingLookup, InitMethod};
use super::eval_values::{eval_static_string, is_global_request_new};
use super::request_url::extract_const_request_url;
use super::scope_walk::ScopeWalker;
use super::ConstRequestUrl;
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, Program};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct ConstId(pub(super) u32);

pub(super) struct ConstDecl<'a> {
    pub(super) init: &'a Expression<'a>,
    pub(super) exported: bool,
    pub(super) ref_count: u32,
    pub(super) safe_ref_count: u32,
}

impl ConstDecl<'_> {
    fn unescaped_object(&self) -> bool {
        !self.exported && self.ref_count > 0 && self.ref_count == self.safe_ref_count
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ConstValue {
    String(String),
    Options(InitMethod),
    Request {
        url: Option<ConstRequestUrl>,
        method: Option<String>,
    },
}

#[derive(Clone, Debug)]
enum ConstState {
    Unvisited,
    Visiting,
    Done(Option<ConstValue>),
}

#[derive(Default)]
pub(super) struct ScopeIndex {
    bound_spans: FxHashSet<u32>,
    const_values: FxHashMap<u32, ConstValue>,
}

impl ScopeIndex {
    pub(super) fn build(program: &Program<'_>, source: &str) -> Self {
        let walked = ScopeWalker::collect(program);
        let mut states = vec![ConstState::Unvisited; walked.const_decls.len()];
        let mut const_values = fx_map();
        if !walked.const_refs.is_empty() {
            let mut resolver = ResolvingLookup {
                source,
                bound_spans: &walked.bound_spans,
                const_refs: &walked.const_refs,
                const_decls: &walked.const_decls,
                states: &mut states,
            };
            let ref_entries: Vec<(u32, ConstId)> = walked
                .const_refs
                .iter()
                .map(|(&span, &id)| (span, id))
                .collect();
            for (span, id) in ref_entries {
                if let Some(value) = resolver.resolve_id(id) {
                    const_values.insert(span, value);
                }
            }
        }
        Self {
            bound_spans: walked.bound_spans,
            const_values,
        }
    }

    pub(super) fn is_bound(&self, span_start: u32) -> bool {
        self.bound_spans.contains(&span_start)
    }

    pub(super) fn const_value(&self, span_start: u32) -> Option<&ConstValue> {
        self.const_values.get(&span_start)
    }
}

struct ResolvingLookup<'r, 'a> {
    source: &'r str,
    bound_spans: &'r FxHashSet<u32>,
    const_refs: &'r FxHashMap<u32, ConstId>,
    const_decls: &'r [ConstDecl<'a>],
    states: &'r mut [ConstState],
}

impl ResolvingLookup<'_, '_> {
    fn resolve_id(&mut self, id: ConstId) -> Option<ConstValue> {
        let idx = id.0 as usize;
        match &self.states[idx] {
            ConstState::Done(val) => return val.clone(),
            ConstState::Visiting => return None,
            ConstState::Unvisited => {}
        }
        self.states[idx] = ConstState::Visiting;
        let decl = &self.const_decls[idx];
        let value = self.evaluate_decl(decl.init, decl.unescaped_object());
        self.states[idx] = ConstState::Done(value.clone());
        value
    }

    fn evaluate_decl(&mut self, init: &Expression<'_>, unescaped: bool) -> Option<ConstValue> {
        if let Some(text) = eval_static_string(init, self, 0) {
            return Some(ConstValue::String(text));
        }
        if !unescaped {
            return None;
        }
        let unwrapped = unwrap_ts_wrappers(init);
        if let Expression::NewExpression(new_expr) = unwrapped {
            if is_global_request_new(new_expr, self) {
                let url = extract_const_request_url(new_expr, self.source, self);
                let method = eval_request_new_method(new_expr, self, 0);
                return Some(ConstValue::Request { url, method });
            }
        }
        match eval_init_expr(unwrapped, self, 0) {
            InitMethod::Unknown => None,
            known_or_absent => Some(ConstValue::Options(known_or_absent)),
        }
    }
}

impl BindingLookup for ResolvingLookup<'_, '_> {
    fn is_bound(&mut self, span_start: u32) -> bool {
        self.bound_spans.contains(&span_start)
    }

    fn resolve_const(&mut self, span_start: u32) -> Option<ConstValue> {
        let id = *self.const_refs.get(&span_start)?;
        self.resolve_id(id)
    }
}

pub(super) fn empty_set() -> FxHashSet<u32> {
    fx_set()
}
