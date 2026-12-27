use super::{Calls, Flow, Origin};
use oxc_ast::ast::{ArrowFunctionExpression, FormalParameters, Function};
use oxc_ast_visit::Visit;
use std::collections::HashSet;

#[derive(Clone, Copy)]
pub(super) enum Helper<'a> {
    Function(&'a Function<'a>, usize),
    Arrow(&'a ArrowFunctionExpression<'a>, usize),
}

impl Helper<'_> {
    // Express reserves four-argument exports for error middleware. Local
    // helpers always receive the actual call arguments, regardless of arity.
    fn handler_values(self) -> Vec<Flow> {
        let params = match self {
            Self::Function(func, _) => &func.params,
            Self::Arrow(arrow, _) => &arrow.params,
        };
        let mut values = vec![Flow::Request, Flow::Response, Flow::Next];
        if params.items.len() == 4 {
            values.insert(0, Flow::None);
        }
        values
    }

    pub(super) fn location(self) -> (u32, usize) {
        match self {
            Self::Function(func, scope) => (func.span.start, scope),
            Self::Arrow(arrow, scope) => (arrow.span.start, scope),
        }
    }
}

// Captures depend on the arguments of the enclosing invocation, not just
// the position of the declaration. Detect recursion separately by declaration site.
pub(super) type Invocation = (u32, Vec<Flow>);

pub(super) enum Step<'a> {
    Enter(Helper<'a>, Vec<Flow>),
    Leave((Invocation, Option<Invocation>)),
}

impl<'a> Calls<'a> {
    fn parameters(&mut self, params: &FormalParameters<'_>, values: &[Flow]) {
        for (index, param) in params.items.iter().enumerate() {
            let flow = values.get(index).copied().unwrap_or_default();
            self.bind_pattern(&param.pattern, Origin::Value(flow));
        }
        if let Some(rest) = &params.rest {
            let tail = values.get(params.items.len()..).unwrap_or_default();
            self.bind_pattern(&rest.rest.argument, Origin::Arguments(tail.to_vec()));
        }
    }

    // None marks the exported handler, before its arity is known.
    pub(super) fn follow(&mut self, target: Origin<'a>, values: Option<Vec<Flow>>) {
        let pair = values
            .as_ref()
            .is_none_or(|args| Flow::collect(args) == Flow::Pair);
        let Origin::Targets(targets) = target else {
            self.forwarded |= pair;
            return;
        };
        if pair {
            self.forwarded |= targets.unknown || !targets.modules.is_empty();
            self.sources.extend(targets.modules);
        }
        // Even a single parameter can complete a pair with a captured value.
        self.pending
            .extend(targets.helpers.into_values().map(|helper| {
                Step::Enter(
                    helper,
                    values.clone().unwrap_or_else(|| helper.handler_values()),
                )
            }));
    }

    // Use a work stack so long chains cannot exhaust the native stack.
    // A back edge is uncertain, but keep inspecting other calls for known children.
    pub(super) fn run(&mut self) {
        let mut active = HashSet::new();
        let mut finished = HashSet::new();
        while let Some(step) = self.pending.pop() {
            let (helper, request) = match step {
                Step::Leave(start) => {
                    let ((site, _), _) = &start;
                    active.remove(site);
                    finished.insert(start);
                    continue;
                }
                Step::Enter(helper, request) => (helper, request),
            };
            let (site, scope) = helper.location();
            // A helper can be read as a closure and again with request
            // parameters. Its nested closures capture different bindings.
            let start = (
                (site, request.clone()),
                self.scopes[scope].request_owner.clone(),
            );
            if finished.contains(&start) {
                continue;
            }
            // A recursive spread can grow its argument vector without bound.
            if !active.insert(site) {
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
                    self.bind("arguments".into(), Origin::Arguments(request.clone()));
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
