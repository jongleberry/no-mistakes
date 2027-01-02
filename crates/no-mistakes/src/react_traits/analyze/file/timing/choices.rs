//! Step and choice records shared by `lost.rs` while walking uncertain calls,
//! member reads, and reassigned function bindings.
use super::{
    reach::Pending,
    resolve::{Arguments, MODULE_OWNER},
    Timing, When,
};
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_span::Span;

pub(super) const MAX_CHOICES: usize = 1024;

#[derive(Clone)]
pub(super) enum Step<'a> {
    Member(Option<&'a str>),
    Call(&'a CallExpression<'a>, Span, Arguments),
    InitCall,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum StepKey<'a> {
    Member(Option<&'a str>),
    Call(Span, Span, Arguments),
    InitCall,
}

pub(super) enum Choice<'a> {
    Expr(&'a Expression<'a>, Span, Vec<Step<'a>>, Arguments),
    Span(Span, Span, Vec<Step<'a>>, Arguments),
}

pub(super) fn step_keys<'a>(steps: &[Step<'a>]) -> Vec<StepKey<'a>> {
    steps
        .iter()
        .map(|step| match step {
            Step::Member(key) => StepKey::Member(*key),
            Step::Call(call, owner, args) => StepKey::Call(call.span, *owner, args.clone()),
            Step::InitCall => StepKey::InitCall,
        })
        .collect()
}

pub(super) struct WalkState<'a> {
    pub(super) choices: Vec<Choice<'a>>,
    remaining: usize,
    pub(super) seen: crate::fx::FxHashSet<(bool, Span, Span, Vec<StepKey<'a>>, Arguments)>,
    pub(super) all_known: bool,
    pub(super) pushed: usize,
    pub(super) target_when: When,
}

impl<'a> WalkState<'a> {
    pub(super) fn new(initial: Choice<'a>, target_when: When) -> Self {
        Self {
            choices: vec![initial],
            remaining: MAX_CHOICES - 1,
            seen: crate::fx::fx_set(),
            all_known: true,
            pushed: 0,
            target_when,
        }
    }

    pub(super) fn schedule(&mut self, choice: Choice<'a>) -> Option<()> {
        self.remaining = self.remaining.checked_sub(1)?;
        self.choices.push(choice);
        Some(())
    }
}

impl Timing<'_> {
    pub(super) fn binding_source(&self, span: Span) -> Option<(Span, &Expression<'_>)> {
        self.argument_sources.get(&span).copied().or_else(|| {
            self.initializers
                .get(&span)
                .map(|&(scope, init)| (scope.unwrap_or(MODULE_OWNER), init))
        })
    }

    pub(super) fn bind_args(
        &self,
        local: Span,
        call_args: &[Argument<'_>],
        caller: Span,
        outer: &Arguments,
    ) -> Arguments {
        let mut captured = outer.clone();
        let values = call_args
            .iter()
            .map(|a| self.argument_value(a.as_expression()?, caller, &mut captured))
            .collect();
        self.arguments(local, call_args, &captured, values, 0)
    }

    pub(super) fn bind_call_for(
        &self,
        target: Span,
        site: (&CallExpression<'_>, Span, &Arguments),
        captured: &Arguments,
        target_when: When,
        pending: &mut Pending,
    ) -> Arguments {
        let (call, call_owner, call_args) = site;
        let mut outer = captured.clone();
        let values = call
            .arguments
            .iter()
            .enumerate()
            .map(|(i, arg)| {
                let expr = arg.as_expression()?;
                if !matches!(self.params[&target].get(i), Some(Some(_))) {
                    self.enqueue(expr, call_owner, call_args, target_when, pending);
                }
                let mut caller_args = call_args.clone();
                let value = self.argument_value(expr, call_owner, &mut caller_args);
                for (scope, vals) in caller_args {
                    if let Some((_, existing)) = outer.iter().find(|(s, _)| *s == scope) {
                        if *existing != vals && target_when != When::Deferred {
                            pending.incomplete = true;
                        }
                    } else {
                        outer.push((scope, vals));
                    }
                }
                value
            })
            .collect();
        self.arguments(target, &call.arguments, &outer, values, 0)
    }
}
