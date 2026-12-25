use super::eval::{eval_init_expr, eval_request_new_method, BindingLookup, InitMethod};
use super::eval_values::{eval_static_string, is_global_request_new, MAX_DEPTH};
use super::request_url::extract_const_request_url;
use super::scope_walk::ScopeWalker;
use super::ConstRequestUrl;
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, Program, VariableDeclarator};
use oxc_ast_visit::{walk, Visit};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct ConstId(pub(super) u32);

pub(super) struct ConstDecl {
    pub(super) decl_span: u32,
    pub(super) exported: bool,
    pub(super) ref_count: u32,
    pub(super) safe_ref_count: u32,
}

impl ConstDecl {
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

#[derive(Default)]
pub(super) struct ScopeIndex {
    bound_spans: FxHashSet<u32>,
    const_values: FxHashMap<u32, ConstValue>,
}

impl ScopeIndex {
    pub(super) fn build(program: &Program<'_>, source: &str) -> Self {
        let walked = ScopeWalker::collect(program);
        let mut const_values = fx_map();
        if !walked.const_refs.is_empty() {
            let mut decl_by_span = fx_map();
            for (idx, decl) in walked.const_decls.iter().enumerate() {
                decl_by_span.insert(decl.decl_span, ConstId(idx as u32));
            }
            let mut values = vec![None; walked.const_decls.len()];
            for _ in 0..MAX_DEPTH {
                let mut pass = ConstEvalPass {
                    source,
                    bound_spans: &walked.bound_spans,
                    const_refs: &walked.const_refs,
                    const_decls: &walked.const_decls,
                    decl_by_span: &decl_by_span,
                    values: &mut values,
                    changed: false,
                };
                pass.visit_program(program);
                if !pass.changed {
                    break;
                }
            }
            for (&span, &id) in &walked.const_refs {
                if let Some(value) = &values[id.0 as usize] {
                    const_values.insert(span, value.clone());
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

struct ConstEvalPass<'r> {
    source: &'r str,
    bound_spans: &'r FxHashSet<u32>,
    const_refs: &'r FxHashMap<u32, ConstId>,
    const_decls: &'r [ConstDecl],
    decl_by_span: &'r FxHashMap<u32, ConstId>,
    values: &'r mut [Option<ConstValue>],
    changed: bool,
}

impl<'a> Visit<'a> for ConstEvalPass<'_> {
    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        if let (Some(&id), Some(init)) = (
            self.decl_by_span.get(&declarator.span.start),
            &declarator.init,
        ) {
            let idx = id.0 as usize;
            if self.values[idx].is_none() {
                let unescaped = self.const_decls[idx].unescaped_object();
                let mut lookup = SnapshotLookup {
                    bound_spans: self.bound_spans,
                    const_refs: self.const_refs,
                    values: self.values,
                };
                if let Some(val) = evaluate_decl(init, self.source, unescaped, &mut lookup) {
                    self.values[idx] = Some(val);
                    self.changed = true;
                }
            }
        }
        walk::walk_variable_declarator(self, declarator);
    }
}

fn evaluate_decl(
    init: &Expression<'_>,
    source: &str,
    unescaped: bool,
    lookup: &mut dyn BindingLookup,
) -> Option<ConstValue> {
    if let Some(text) = eval_static_string(init, lookup, 0) {
        return Some(ConstValue::String(text));
    }
    let unwrapped = unwrap_ts_wrappers(init);
    if let Expression::NewExpression(new_expr) = unwrapped {
        if is_global_request_new(new_expr, lookup) {
            if !unescaped {
                return Some(ConstValue::Request {
                    url: None,
                    method: None,
                });
            }
            let url = extract_const_request_url(new_expr, source, lookup);
            let method = eval_request_new_method(new_expr, lookup, 0);
            return Some(ConstValue::Request { url, method });
        }
    }
    if !unescaped {
        return None;
    }
    match eval_init_expr(unwrapped, lookup, 0) {
        InitMethod::Unknown => None,
        known_or_absent => Some(ConstValue::Options(known_or_absent)),
    }
}

struct SnapshotLookup<'r> {
    bound_spans: &'r FxHashSet<u32>,
    const_refs: &'r FxHashMap<u32, ConstId>,
    values: &'r [Option<ConstValue>],
}

impl BindingLookup for SnapshotLookup<'_> {
    fn is_bound(&mut self, span_start: u32) -> bool {
        self.bound_spans.contains(&span_start)
    }

    fn resolve_const(&mut self, span_start: u32) -> Option<ConstValue> {
        let id = *self.const_refs.get(&span_start)?;
        self.values[id.0 as usize].clone()
    }
}

pub(super) fn empty_set() -> FxHashSet<u32> {
    fx_set()
}
