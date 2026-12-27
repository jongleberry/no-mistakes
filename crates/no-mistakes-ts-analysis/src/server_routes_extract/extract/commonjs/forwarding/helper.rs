use super::{binding_name, binding_names, Calls, Origin};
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
    Enter(Helper<'a>, bool),
    Leave((u32, bool, Option<u32>)),
}

impl<'a> Calls<'a> {
    fn parameters(&mut self, params: &FormalParameters<'_>, request: bool) {
        for (index, param) in params.items.iter().enumerate() {
            for name in binding_names(&param.pattern) {
                let origin = match (request, index, binding_name(&param.pattern)) {
                    (true, 0, Some(_)) => Origin::Request,
                    (true, 1, Some(_)) => Origin::Response,
                    _ => Origin::Unknown,
                };
                self.bind(name, origin);
            }
        }
        if let Some(rest) = &params.rest {
            if let Some(name) = binding_name(&rest.rest.argument) {
                self.bind(
                    name,
                    if request && params.items.is_empty() {
                        Origin::Rest
                    } else {
                        Origin::Unknown
                    },
                );
            }
        }
    }

    pub(super) fn follow(&mut self, target: Origin<'a>) {
        let Origin::Targets(targets) = target else {
            self.forwarded = true;
            return;
        };
        self.forwarded |= targets.unknown || !targets.modules.is_empty();
        self.sources.extend(targets.modules);
        self.pending.extend(
            targets
                .helpers
                .into_values()
                .map(|helper| Step::Enter(helper, true)),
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
            let start = (start, request, self.scopes[scope].request_owner);
            if finished.contains(&start) {
                continue;
            }
            if !active.insert(start) {
                self.forwarded = true;
                continue;
            }
            self.pending.push(Step::Leave(start));
            // Resolve captured names where the helper was defined.
            self.current = scope;
            self.push_scope();
            if request {
                self.scopes[self.current].request_owner = Some(start.0);
            }
            match helper {
                Helper::Function(func, _) => {
                    self.parameters(&func.params, request);
                    self.visit_formal_parameters(&func.params);
                    self.bind(
                        "arguments".into(),
                        if request {
                            Origin::Rest
                        } else {
                            Origin::Unknown
                        },
                    );
                    if let Some(body) = &func.body {
                        self.visit_function_body(body);
                    } else {
                        self.forwarded = true;
                    }
                }
                Helper::Arrow(arrow, _) => {
                    self.parameters(&arrow.params, request);
                    self.visit_formal_parameters(&arrow.params);
                    self.visit_arrow_function_body(&arrow.body);
                }
            }
        }
    }
}
