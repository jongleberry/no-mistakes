mod batch_flow;
mod bindings;
mod bounds;
mod builder;
mod builder_batch;
mod builder_scalar;
mod builder_setters;
mod control_flow;
mod flow;
mod receivers;
mod retry_paths;
mod scope;
mod scope_merge;
mod visit;
mod visit_calls;

use crate::facts::{DynamoFileFacts, DynamoLanguage, DynamoOpKind, DynamoOperationFact};
use builder::apply_chain_setters;
use receivers::{ImportScope, RustClientContext};
use rustc_hash::{FxHashMap, FxHashSet};
use scope::{BuilderAccum, BuilderSlot};
use syn::visit::Visit;
use syn::Expr;

/// Extract normalized DynamoDB operation facts from one Rust source file.
pub fn extract_rust_file_facts(
    rel_path: &str,
    source: &str,
    custom_wrappers: &[String],
) -> DynamoFileFacts {
    if !source.contains("aws_sdk_dynamodb")
        && !(source.contains("send")
            && ["table_name", "scan", "query", "_item"]
                .iter()
                .any(|hint| source.contains(hint)))
        && !custom_wrappers.iter().any(|w| source.contains(w.as_str()))
    {
        return DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::Rust,
            operations: Vec::new(),
            unresolved_send_lines: Vec::new(),
            parse_error: None,
        };
    }
    let Ok(file) = syn::parse_file(source) else {
        return DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::Rust,
            operations: Vec::new(),
            unresolved_send_lines: Vec::new(),
            parse_error: Some(format!("failed to parse Rust source {rel_path}")),
        };
    };
    let client_ctx = RustClientContext::from_file(&file);
    let mut collector = RustCollector::new(rel_path, source, custom_wrappers, client_ctx);
    collector.flow.visit_file(&file);
    collector.visit_file(&file);
    DynamoFileFacts {
        file: rel_path.to_owned(),
        language: DynamoLanguage::Rust,
        operations: collector.operations,
        unresolved_send_lines: collector.unresolved_send_lines,
        parse_error: None,
    }
}

struct RustCollector<'a> {
    rel_path: &'a str,
    source: &'a str,
    custom_wrappers: FxHashSet<String>,
    client_ctx: RustClientContext,
    loop_depth: usize,
    loop_key: Option<usize>,
    flow: crate::flow_index::FlowIndex,
    fn_bodies: Vec<(usize, usize)>,
    wrapper_ops: FxHashMap<String, DynamoOpKind>,
    current_fn: Option<String>,
    current_impl_type: Option<String>,
    mod_stack: Vec<String>,
    local_vec_scopes: Vec<FxHashMap<String, Option<usize>>>,
    client_var_scopes: Vec<FxHashMap<String, bool>>,
    var_struct_scopes: Vec<FxHashMap<String, Option<String>>>,
    local_builder_scopes: Vec<FxHashMap<String, BuilderSlot>>,
    block_use_scopes: Vec<ImportScope>,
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
            loop_key: None,
            flow: Default::default(),
            fn_bodies: Vec::new(),
            wrapper_ops: FxHashMap::default(),
            current_fn: None,
            current_impl_type: None,
            mod_stack: Vec::new(),
            local_vec_scopes: vec![FxHashMap::default()],
            client_var_scopes: vec![FxHashMap::default()],
            var_struct_scopes: vec![FxHashMap::default()],
            local_builder_scopes: vec![FxHashMap::default()],
            block_use_scopes: Vec::new(),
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
        if let Some(fn_name) = &self.current_fn {
            self.wrapper_ops
                .entry(fn_name.clone())
                .or_insert(fact.operation);
        }
        self.operations.push(fact);
    }

    fn with_loop(&mut self, span: proc_macro2::Span, walk_fn: impl FnOnce(&mut Self)) {
        self.loop_depth += 1;
        let prev = self.loop_key;
        let prev_ret = self.in_return_position;
        self.in_return_position = false;
        self.loop_key = Some(span.byte_range().start);
        self.fn_bodies.push((span.start().line, span.end().line));
        walk_fn(self);
        self.fn_bodies.pop();
        self.loop_depth -= 1;
        self.loop_key = prev;
        self.in_return_position = prev_ret;
    }
}
