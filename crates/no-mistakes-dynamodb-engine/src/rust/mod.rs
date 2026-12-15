mod bindings;
mod builder;
mod builder_batch;
mod builder_setters;
mod control_flow;
mod receivers;
mod scope;
mod visit;

use crate::facts::{DynamoFileFacts, DynamoLanguage, DynamoOpKind, DynamoOperationFact};
use builder::apply_chain_setters;
use receivers::RustClientContext;
use rustc_hash::{FxHashMap, FxHashSet};
use scope::{BuilderAccum, LocalBuilderEntry};
use syn::visit::Visit;
use syn::Expr;

/// Extract normalized DynamoDB operation facts from one Rust source file.
pub fn extract_rust_file_facts(
    rel_path: &str,
    source: &str,
    custom_wrappers: &[String],
) -> DynamoFileFacts {
    if !source.contains("aws_sdk_dynamodb")
        && !custom_wrappers.iter().any(|w| source.contains(w.as_str()))
    {
        return DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::Rust,
            operations: Vec::new(),
            parse_error: None,
        };
    }
    let Ok(file) = syn::parse_file(source) else {
        return DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::Rust,
            operations: Vec::new(),
            parse_error: Some(format!("failed to parse Rust source {rel_path}")),
        };
    };
    let client_ctx = RustClientContext::from_file(&file);
    let mut collector = RustCollector::new(rel_path, source, custom_wrappers, client_ctx);
    collector.visit_file(&file);
    DynamoFileFacts {
        file: rel_path.to_owned(),
        language: DynamoLanguage::Rust,
        operations: collector.operations,
        parse_error: None,
    }
}

struct RustCollector<'a> {
    rel_path: &'a str,
    source: &'a str,
    custom_wrappers: FxHashSet<String>,
    client_ctx: RustClientContext,
    loop_depth: usize,
    loop_header: Option<(usize, usize)>,
    fn_bodies: Vec<(usize, usize)>,
    wrapper_ops: FxHashMap<String, DynamoOpKind>,
    current_fn: Option<String>,
    local_vec_scopes: Vec<FxHashMap<String, Option<usize>>>,
    client_var_scopes: Vec<FxHashMap<String, bool>>,
    local_builder_scopes: Vec<FxHashMap<String, Option<LocalBuilderEntry>>>,
    direct_return_call_line: Option<usize>,
    operations: Vec<DynamoOperationFact>,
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
            loop_header: None,
            fn_bodies: Vec::new(),
            wrapper_ops: FxHashMap::default(),
            current_fn: None,
            local_vec_scopes: vec![FxHashMap::default()],
            client_var_scopes: vec![FxHashMap::default()],
            local_builder_scopes: vec![FxHashMap::default()],
            direct_return_call_line: None,
            operations: Vec::new(),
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
        apply_chain_setters(chain, &mut fact, &mut accum, &self.local_vec_scopes);
        (fact, accum)
    }

    fn finish_fact(
        &mut self,
        mut fact: DynamoOperationFact,
        chain: &[(&syn::Ident, Vec<&Expr>, usize)],
        saved_paginator: bool,
    ) {
        let chain_names: Vec<String> = chain.iter().map(|(m, _, _)| m.to_string()).collect();
        let block = self
            .fn_bodies
            .last()
            .map_or_else(|| self.source.to_owned(), |(s, e)| self.slice_lines(*s, *e));
        let hdr = self.loop_header.map(|(s, e)| self.slice_lines(s, e));
        let direct_return = self.direct_return_call_line == Some(fact.line)
            || chain
                .iter()
                .any(|(_, _, l)| self.direct_return_call_line == Some(*l));
        control_flow::apply_rust_block_context(
            &mut fact,
            &chain_names,
            &block,
            hdr.as_deref(),
            saved_paginator,
            direct_return,
        );
        if let Some(fn_name) = &self.current_fn {
            self.wrapper_ops
                .entry(fn_name.clone())
                .or_insert(fact.operation);
        }
        self.operations.push(fact);
    }

    fn with_loop(&mut self, span: proc_macro2::Span, walk_fn: impl FnOnce(&mut Self)) {
        self.loop_depth += 1;
        let prev = self.loop_header;
        self.loop_header = Some((span.start().line, span.start().line + 2));
        self.fn_bodies.push((span.start().line, span.end().line));
        walk_fn(self);
        self.fn_bodies.pop();
        self.loop_depth -= 1;
        self.loop_header = prev;
    }
}

pub(super) fn has_iterator_adapter(chain: &[(&syn::Ident, Vec<&Expr>, usize)]) -> bool {
    chain.iter().any(|(m, _, _)| {
        matches!(
            m.to_string().as_str(),
            "iter" | "into_iter" | "iter_mut" | "par_iter" | "chars" | "bytes" | "lines"
        )
    })
}

pub(super) fn unwrap_return_call_line(mut expr: &Expr) -> Option<usize> {
    for _ in 0..8 {
        match expr {
            Expr::Await(a) => expr = &a.base,
            Expr::Try(t) => expr = &t.expr,
            Expr::Paren(p) => expr = &p.expr,
            Expr::Call(call)
                if call.args.len() == 1
                    && matches!(&*call.func, Expr::Path(p) if p.path.is_ident("Ok")) =>
            {
                expr = call.args.first()?;
            }
            Expr::MethodCall(mc) => {
                let name = mc.method.to_string();
                if matches!(name.as_str(), "send" | "collect") {
                    return Some(mc.method.span().start().line);
                }
                if matches!(
                    name.as_str(),
                    "map_err" | "into" | "context" | "with_context"
                ) {
                    expr = &mc.receiver;
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }
    None
}
