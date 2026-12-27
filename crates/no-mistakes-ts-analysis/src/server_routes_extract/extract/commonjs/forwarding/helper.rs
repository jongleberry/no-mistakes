use super::{binding_name, binding_names, Calls, Flow, Origin};
use oxc_ast::ast::{ArrowFunctionExpression, FormalParameters, Function};
use oxc_ast_visit::Visit;
use std::collections::HashSet;

#[derive(Clone, Copy)]
pub(super) enum Helper<'a> {
    Function(&'a Function<'a>, usize),
    Arrow(&'a ArrowFunctionExpression<'a>, usize),
}

impl Helper<'_> {
    pub(super) fn location(self) -> (u32, usize) {
        match self {
            Self::Function(func, scope) => (func.span.start, scope),
            Self::Arrow(arrow, scope) => (arrow.span.start, scope),
        }
    }
}

pub(super) enum Step<'a> {
    Enter(Helper<'a>, Vec<Flow>),
    Leave((u32, Vec<Flow>, Option<u32>)),
}

impl<'a> Calls<'a> {
    fn parameters(&mut self, params: &FormalParameters<'_>, values: &[Flow]) {
        for (index, param) in params.items.iter().enumerate() {
            for name in binding_names(&param.pattern) {
                let flow = values.get(index).copied().unwrap_or_default();
                self.bind(name, Origin::Value(flow));
            }
        }
        if let Some(rest) = &params.rest {
            if let Some(name) = binding_name(&rest.rest.argument) {
                let tail = values.get(params.items.len()..).unwrap_or_default();
                self.bind(name, Origin::Value(Flow::collect(tail)));
            }
        }
    }

    pub(super) fn follow(&mut self, target: Origin<'a>, values: Vec<Flow>) {
        let pair = Flow::collect(&values) == Flow::Pair;
        let Origin::Targets(targets) = target else {
            self.forwarded |= pair;
            return;
        };
        if pair {
            self.forwarded |= targets.unknown || !targets.modules.is_empty();
            self.sources.extend(targets.modules);
        }
        // Even a single parameter can complete a pair with a captured value.
        self.pending.extend(
            targets
                .helpers
                .into_values()
                .map(|helper| Step::Enter(helper, values.clone())),
        );
    }

    // Use a work stack so long chains cannot exhaust the native stack.
    // A back edge is uncertain, but keep inspecting other calls for known children.
    pub(super) fn run(&mut self) {
        let mut active = HashSet::new();
        let mut finished = HashSet::new();
        while let Some(step) = self.pending.pop() {
            let (helper, request) = match step {
                Step::Leave(start) => {
                    active.remove(&start);
                    finished.insert(start);
                    continue;
                }
                Step::Enter(helper, request) => (helper, request),
            };
            let (start, scope) = helper.location();
            // A helper can be read as a closure and again with request
            // parameters. Its nested closures capture different bindings.
            let start = (start, request.clone(), self.scopes[scope].request_owner);
            if finished.contains(&start) {
                continue;
            }
            if !active.insert(start.clone()) {
                self.forwarded |= Flow::collect(&request) == Flow::Pair;
                continue;
            }
            self.pending.push(Step::Leave(start.clone()));
            // Resolve captured names where the helper was defined.
            self.current = scope;
            self.push_scope();
            if !request.is_empty() {
                self.scopes[self.current].request_owner = Some(start.0);
            }
            match helper {
                Helper::Function(func, _) => {
                    self.parameters(&func.params, &request);
                    self.visit_formal_parameters(&func.params);
                    self.bind("arguments".into(), Origin::Value(Flow::collect(&request)));
                    if let Some(body) = &func.body {
                        self.visit_function_body(body);
                    } else {
                        self.forwarded |= Flow::collect(&request) == Flow::Pair;
                    }
                }
                Helper::Arrow(arrow, _) => {
                    self.parameters(&arrow.params, &request);
                    self.visit_formal_parameters(&arrow.params);
                    self.visit_arrow_function_body(&arrow.body);
                }
            }
        }
    }
}
