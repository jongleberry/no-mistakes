use super::{Calls, Origin};
use oxc_ast::ast::{ArrowFunctionExpression, Function};
use oxc_ast_visit::Visit;
use std::collections::HashSet;

#[derive(Clone, Copy)]
pub(super) enum Helper<'a> {
    Function(&'a Function<'a>, usize),
    Arrow(&'a ArrowFunctionExpression<'a>, usize),
}

pub(super) enum Step<'a> {
    Enter(Helper<'a>, bool),
    Leave((u32, bool)),
}

impl<'a> Calls<'a> {
    pub(super) fn follow(&mut self, target: Origin<'a>) {
        match target {
            Origin::Local(helper) => self.pending.push(Step::Enter(helper, true)),
            Origin::Modules(sources) => {
                self.forwarded = true;
                self.sources.extend(sources);
            }
            _ => self.forwarded = true,
        }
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
            let (start, scope) = match helper {
                Helper::Function(func, scope) => (func.span.start, scope),
                Helper::Arrow(arrow, scope) => (arrow.span.start, scope),
            };
            let start = (start, request);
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
            match helper {
                Helper::Function(func, _) => {
                    self.parameters(&func.params, request);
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
                    self.visit_arrow_function_body(&arrow.body);
                }
            }
        }
    }
}
