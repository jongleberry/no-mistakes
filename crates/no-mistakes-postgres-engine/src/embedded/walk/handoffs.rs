//! A local declaration has a closed set of callers only if every use of
//! its binding is a direct call. Keep syntax independent of executor profiles.
use super::ScopeVisitor;
use crate::fx::FxHashMap;
use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, CallExpression, Expression, Program, Statement,
};
use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::GetSpan;
use std::sync::Arc;

mod callbacks;
mod queries;
mod source;
use source::Sources;

#[derive(Default)]
pub(super) struct Inputs {
    callbacks: Vec<callbacks::Callback>,
    parameters: Vec<Parameter>,
    text: FxHashMap<oxc_span::Span, String>,
}

struct Parameter {
    helper: String,
    start: u32,
    arguments: Vec<Source>,
}

enum Source {
    Import(String),
    Scoped(String, u32),
}

impl Source {
    // Transaction summaries keep the caller's bind values and inventory key.
    // A second, body-local execution would duplicate or move the existing site.
    fn proves_parameter(&self, visitor: &ScopeVisitor<'_>) -> bool {
        !(visitor.executor_options.track_transaction_helpers && matches!(self, Self::Scoped(..)))
            && self.proven(visitor)
    }

    fn proven(&self, visitor: &ScopeVisitor<'_>) -> bool {
        match self {
            Self::Import(name) => {
                visitor.bindings.contains(name)
                    && visitor
                        .imported_value_origins
                        .get(name)
                        .is_some_and(|(_, export)| {
                            visitor.executor_options.selects_executor_name(export)
                        })
            }
            Self::Scoped(name, start) => visitor.scoped.contains_declaration(name, *start),
        }
    }
}

impl<'a> ScopeVisitor<'a> {
    pub(super) fn walk_with_inputs(
        &mut self,
        program: &Program<'a>,
        shared: Option<&super::SharedWalkInputs>,
    ) {
        use oxc_ast_visit::Visit;
        self.install_inputs(program, shared);
        let opened_walk = self.prepare_opened_walk(program);
        self.visit_program(program);
        self.finish_opened_transaction_gaps(opened_walk);
        self.link_callbacks();
    }

    fn install_inputs(&mut self, program: &Program<'_>, shared: Option<&super::SharedWalkInputs>) {
        // A transaction-sensitive check needs each caller's options as well as
        // the text. A body-local call would look like an autocommit execution.
        if self.head_calls_only
            || self.configured_module.is_empty()
            || self.executor_options.follow_callable_transactions
        {
            return;
        }
        let collect = || Arc::new(Inputs::collect(program));
        let inputs = shared.map_or_else(collect, |s| Arc::clone(s.inputs.get_or_init(collect)));
        for param in &inputs.parameters {
            if !self.forwarded.functions.contains_key(&param.helper)
                && param
                    .arguments
                    .iter()
                    .all(|source| source.proves_parameter(self))
            {
                self.method_parameters.insert(param.start);
            }
        }
        inputs.install_callbacks(self);
        self.inputs = Some(inputs);
    }
}

fn calls<'a>(
    sources: &Sources<'a>,
    id: &BindingIdentifier<'_>,
) -> Option<Vec<&'a CallExpression<'a>>> {
    sources.stable(id)?;
    let semantic = sources.semantic;
    let mut calls = Vec::new();
    for reference in semantic
        .scoping()
        .get_resolved_references(id.symbol_id.get()?)
    {
        let nodes = semantic.nodes();
        let node = reference.node_id();
        let AstKind::CallExpression(call) = nodes.parent_kind(node) else {
            return None;
        };
        if call.optional
            || call.callee.span() != nodes.kind(node).span()
            || call.arguments.iter().any(|arg| arg.is_spread())
        {
            return None;
        }
        calls.push(call);
    }
    (!calls.is_empty()).then_some(calls)
}

impl Inputs {
    fn collect(program: &Program<'_>) -> Self {
        let mut inputs = Self::default();
        if !program
            .body
            .iter()
            .any(|stmt| matches!(stmt, Statement::ImportDeclaration(_)))
            || !program
                .body
                .iter()
                .any(|stmt| matches!(stmt, Statement::FunctionDeclaration(_)))
        {
            return inputs;
        }
        let result = SemanticBuilder::new().with_build_nodes(true).build(program);
        let semantic = &result.semantic;
        if !result.diagnostics.is_empty() || semantic.nodes().iter().any(|node| {
            matches!(node.kind(), AstKind::IdentifierReference(id) if matches!(id.name.as_str(), "eval" | "arguments"))
        }) {
            return inputs;
        }
        let sources = Sources::new(semantic);
        for stmt in &program.body {
            let Statement::FunctionDeclaration(function) = stmt else {
                continue;
            };
            let Some(id) = function.id.as_ref() else {
                continue;
            };
            let Some(sites) = calls(&sources, id) else {
                continue;
            };
            let Some(body) = &function.body else { continue };
            for (index, param) in function.params.items.iter().enumerate() {
                let BindingPattern::BindingIdentifier(name) = &param.pattern else {
                    continue;
                };
                if param.initializer.is_some() || sources.stable(name).is_none() {
                    continue;
                }
                let Some(args) = sites
                    .iter()
                    .map(|call| call.arguments.get(index)?.as_expression())
                    .collect::<Option<Vec<_>>>()
                else {
                    continue;
                };
                // A callable identity says nothing about a mutable .query member.
                if calls(&sources, name).is_some() {
                    if let Some(arguments) = args.iter().map(|expr| sources.source(expr)).collect()
                    {
                        inputs.parameters.push(Parameter {
                            helper: id.name.to_string(),
                            start: name.span.start,
                            arguments,
                        });
                    }
                }
                inputs.callback(&sources, name, &args);
                inputs.query_parameter(semantic, name, &args);
            }
            if !function.r#async && !function.generator {
                inputs.query_return(&body.statements, &sites);
            }
        }
        inputs
    }
}
