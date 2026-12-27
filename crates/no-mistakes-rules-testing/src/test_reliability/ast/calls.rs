use super::super::playwright_provenance::{ImportRef, WrapperCall};
use super::bindings::Runner::{Bun, Jest, Playwright};
use super::configs::{Choices, ChoicesFeasibility, RetryEval};
use super::playwright_bindings::ValueTrace;
use super::{literal_object, property, Collector, Origin, Shape};
use crate::test_reliability::Position;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::CallExpression;
use oxc_span::GetSpan;
use std::sync::Arc;

mod receiver;
use receiver::receiver_label;

enum TestCall {
    RetryOptions(&'static str),
    PlaywrightConfigure,
    PlaywrightSerial,
    JestRetry,
}

struct PendingPlaywright {
    import: Option<ImportRef>,
    candidates: Vec<ImportRef>,
    binding: Option<Arc<str>>,
    wrappers: Vec<WrapperCall>,
    unresolved_reason: Option<&'static str>,
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn collect_calls(&mut self) {
        let nodes = self.bindings.semantic.nodes();
        for node in nodes.iter() {
            let Some(call) = node.kind().as_call_expression() else {
                continue;
            };
            if let Some((kind, origin, pending)) = self
                .test_call(call)
                .filter(|(_, origin, _)| self.demand.includes(*origin))
            {
                let choices = self.call_enclosing_choices(node.id());
                let start = self.locations.len();
                self.record_call(call, kind, &choices);
                super::drop_repeated_unverified(&mut self.locations, start);
                if let Some(pending) = pending {
                    for location in &mut self.locations[start..] {
                        location.origin = origin;
                        location.playwright_import.clone_from(&pending.import);
                        location
                            .playwright_candidates
                            .clone_from(&pending.candidates);
                        location.playwright_binding.clone_from(&pending.binding);
                        location.playwright_wrappers.clone_from(&pending.wrappers);
                        location.unresolved_reason = pending.unresolved_reason;
                    }
                } else {
                    for location in &mut self.locations[start..] {
                        location.origin = origin;
                    }
                }
            }
        }
    }

    pub(super) fn is_test_call(&self, call: &CallExpression<'_>) -> bool {
        self.test_call(call).is_some()
    }

    fn test_call(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<(TestCall, Origin, Option<PendingPlaywright>)> {
        if let Some(global) = self.bindings.vitest_registration(&call.callee) {
            let origin = if global {
                Origin::VitestGlobal
            } else {
                Origin::Standard
            };
            return Some((TestCall::RetryOptions("Vitest retry"), origin, None));
        }
        let Some((runner, members)) = self.bindings.call(&call.callee) else {
            return self.playwright_fixture_call(call);
        };
        let (kind, origin) = match (runner, members.as_slice()) {
            (Bun, ["test" | "it"] | ["test" | "it", "only" | "skip"]) => {
                (TestCall::RetryOptions("Bun retry"), Origin::Standard)
            }
            (Playwright, ["test", "describe", "configure"]) => {
                (TestCall::PlaywrightConfigure, Origin::Playwright)
            }
            (Playwright, ["test", "describe", "serial", ..]) => {
                (TestCall::PlaywrightSerial, Origin::Playwright)
            }
            (Jest, ["jest", "retryTimes"]) => (TestCall::JestRetry, Origin::Standard),
            _ => return None,
        };
        Some((kind, origin, None))
    }

    fn playwright_fixture_call(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<(TestCall, Origin, Option<PendingPlaywright>)> {
        if !self.demand.playwright_tests {
            return None;
        }
        let member = unwrap_ts_wrappers(&call.callee).as_member_expression()?;
        let (kind, describe) = match member.static_property_name()?.as_str()? {
            "configure" => (TestCall::PlaywrightConfigure, member.object()),
            "serial" => (TestCall::PlaywrightSerial, member.object()),
            "only" | "skip" | "fixme" => {
                let serial = unwrap_ts_wrappers(member.object()).as_member_expression()?;
                if serial.static_property_name()?.as_str()? != "serial" {
                    return None;
                }
                (TestCall::PlaywrightSerial, serial.object())
            }
            _ => return None,
        };
        let describe = unwrap_ts_wrappers(describe).as_member_expression()?;
        if describe.static_property_name()?.as_str()? != "describe" {
            return None;
        }
        let receiver = describe.object();
        let pending = match self.bindings.playwright_value_origin(receiver) {
            ValueTrace::Resolved(init) => (!init.import.is_playwright_test()
                || !init.wrappers.is_empty())
            .then(|| PendingPlaywright {
                import: Some(init.import),
                candidates: Vec::new(),
                binding: receiver_label(receiver),
                wrappers: init.wrappers,
                unresolved_reason: None,
            }),
            ValueTrace::Unresolved(reason, candidates) => Some(PendingPlaywright {
                import: None,
                candidates,
                binding: receiver_label(receiver),
                wrappers: Vec::new(),
                unresolved_reason: Some(reason),
            }),
            ValueTrace::None => return None,
        };
        Some((kind, Origin::Playwright, pending))
    }

    fn record_call(
        &mut self,
        call: &'ast CallExpression<'ast>,
        kind: TestCall,
        choices: &Choices<'ast>,
    ) {
        match kind {
            TestCall::RetryOptions(label) => {
                for argument in call.arguments.iter().skip(1) {
                    if let Some(retry) = argument
                        .as_expression()
                        .and_then(literal_object)
                        .and_then(|object| property(object, "retry"))
                    {
                        self.property_retry(label, retry, None, choices);
                    }
                }
            }
            TestCall::PlaywrightConfigure => {
                if let Some(argument) = call.arguments.first() {
                    self.playwright_configure_options(argument, choices);
                }
            }
            TestCall::PlaywrightSerial => match self.choices_feasibility(choices) {
                ChoicesFeasibility::Impossible => {}
                ChoicesFeasibility::Uncomparable => self.record(
                    Shape::UnreadSerial("Playwright test.describe.serial"),
                    call.callee.span(),
                    None,
                ),
                ChoicesFeasibility::Feasible | ChoicesFeasibility::UncertainContext => self.record(
                    Shape::Serial("Playwright test.describe.serial"),
                    call.callee.span(),
                    None,
                ),
            },
            TestCall::JestRetry => {
                let shape = match call
                    .arguments
                    .first()
                    .and_then(|arg| arg.as_expression())
                    .map(|expr| self.retry_count_under(expr, choices))
                {
                    Some(RetryEval::Known(count)) => Shape::Retry("Jest retryTimes", Some(count)),
                    Some(RetryEval::Unanalyzable) => {
                        Shape::UnreadRetry("Jest retryTimes", Position::Condition)
                    }
                    Some(RetryEval::Unverified) | None => Shape::Retry("Jest retryTimes", None),
                };
                self.record(shape, call.callee.span(), None);
            }
        }
    }
}
