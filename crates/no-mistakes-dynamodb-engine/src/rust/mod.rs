mod batch_flow;
mod bindings;
mod bounds;
mod branch_value;
mod builder;
mod builder_batch;
mod builder_scalar;
mod builder_setters;
mod control_flow;
mod filter_setter;
mod flow;
mod items;
mod patterns;
mod receivers;
mod retry_paths;
mod scope;
mod scope_merge;
mod static_receivers;
mod visit;
mod visit_calls;
mod visit_control;

use crate::facts::{DynamoFileFacts, DynamoLanguage, DynamoOpKind, DynamoOperationFact};
use builder::apply_chain_setters;
use receivers::{ImportScope, RustClientContext};
use rustc_hash::{FxHashMap, FxHashSet};
use scope::{BuilderAccum, BuilderScope};
use syn::Expr;

mod prepared;
pub use prepared::{extract_rust_file_facts, RustSource};

struct RustCollector<'a> {
    rel_path: &'a str,
    source: &'a str,
    custom_wrappers: FxHashSet<String>,
    client_ctx: RustClientContext,
    loop_depth: usize,
    retesting: bool,
    loop_key: Option<usize>,
    flow: crate::flow_index::FlowIndex,
    fn_bodies: Vec<(usize, usize)>,
    wrapper_ops: FxHashMap<String, DynamoOpKind>,
    /// The enclosing function's name and the offset that identifies it.
    current_fn: Option<(String, usize)>,
    judged_fns: FxHashSet<usize>,
    current_impl_type: Option<String>,
    mod_stack: Vec<String>,
    local_vec_scopes: Vec<FxHashMap<String, Option<usize>>>,
    client_var_scopes: Vec<FxHashMap<String, bool>>,
    var_struct_scopes: Vec<FxHashMap<String, Option<String>>>,
    local_builder_scopes: Vec<BuilderScope>,
    block_use_scopes: Vec<ImportScope>,
    block_item_scopes: Vec<items::ItemScope>,
    direct_return_call_line: Option<usize>,
    in_return_position: bool,
    operations: Vec<DynamoOperationFact>,
    unresolved_send_lines: Vec<usize>,
}

impl<'a> RustCollector<'a> {
    fn new(
        rel_path: &'a str,
        source: &'a str,
        custom_wrappers: &[String],
        client_ctx: RustClientContext,
    ) -> Self {
        Self {
            rel_path,
            source,
            custom_wrappers: custom_wrappers.iter().cloned().collect(),
            client_ctx,
            loop_depth: 0,
            retesting: false,
            loop_key: None,
            flow: Default::default(),
            fn_bodies: Vec::new(),
            wrapper_ops: FxHashMap::default(),
            current_fn: None,
            judged_fns: FxHashSet::default(),
            current_impl_type: None,
            mod_stack: Vec::new(),
            local_vec_scopes: vec![FxHashMap::default()],
            client_var_scopes: vec![FxHashMap::default()],
            var_struct_scopes: vec![FxHashMap::default()],
            local_builder_scopes: vec![BuilderScope::default()],
            block_use_scopes: Vec::new(),
            block_item_scopes: Vec::new(),
            direct_return_call_line: None,
            in_return_position: false,
            operations: Vec::new(),
            unresolved_send_lines: Vec::new(),
        }
    }

    fn slice_lines(&self, start_line: usize, end_line: usize) -> String {
        self.source
            .lines()
            .skip(start_line.saturating_sub(1))
            .take(end_line.saturating_sub(start_line) + 1)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn build_chain_fact(
        &self,
        mut fact: DynamoOperationFact,
        mut accum: BuilderAccum,
        chain: &[(&syn::Ident, Vec<&Expr>, usize)],
    ) -> (DynamoOperationFact, BuilderAccum) {
        fact.in_loop = self.loop_depth > 0;
        for (method, _, _) in chain {
            if *method == "set_exclusive_start_key" || *method == "exclusive_start_key" {
                accum.cursor = self
                    .flow
                    .setters
                    .get(&method.span().byte_range().start)
                    .cloned();
            }
        }
        apply_chain_setters(chain, &mut fact, &mut accum, &self.local_vec_scopes);
        (fact, accum)
    }

    fn finish_fact(
        &mut self,
        mut fact: DynamoOperationFact,
        chain: &[(&syn::Ident, Vec<&Expr>, usize)],
        saved_paginator: bool,
        cursor: Option<crate::flow_index::Request>,
    ) {
        let block = self
            .fn_bodies
            .last()
            .map_or_else(|| self.source.to_owned(), |(s, e)| self.slice_lines(*s, *e));
        let direct_return = self.direct_return_call_line == Some(fact.line)
            || chain
                .iter()
                .any(|(_, _, l)| self.direct_return_call_line == Some(*l));
        if saved_paginator {
            fact.operation = match fact.operation {
                DynamoOpKind::Scan => DynamoOpKind::PaginateScan,
                DynamoOpKind::Query => DynamoOpKind::PaginateQuery,
                other => other,
            };
        }
        let call = chain
            .last()
            .map_or(usize::MAX, |(id, _, _)| id.span().byte_range().start);
        if cursor.is_some() {
            self.flow.calls.entry(call).or_default().cursor = cursor;
        }
        self.flow.classify(
            &mut fact,
            call,
            self.loop_key,
            direct_return,
            chain.iter().any(|(m, _, _)| *m == "take"),
        );
        fact.post_read_filter |= fact.operation.is_read() && control_flow::post_filter(&block);
        if let Some((fn_name, id)) = &self.current_fn {
            self.judged_fns.insert(*id);
            self.wrapper_ops
                .entry(fn_name.clone())
                .or_insert(fact.operation);
        }
        self.operations.push(fact);
    }
}
