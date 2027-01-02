//! Step and choice records shared by `lost.rs` while walking uncertain calls,
//! member reads, and reassigned function bindings.
use super::{
    reach::Pending,
    resolve::{Arguments, MODULE_OWNER},
    Timing, When,
};
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_span::{GetSpan, Span};

pub(super) const MAX_CHOICES: usize = 1024;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum BoundArg {
    Known(Span),
    Spread,
    Missing,
}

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

    pub(super) fn spread_or_missing(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &Arguments,
    ) -> BoundArg {
        if let Expression::Identifier(id) = expr.get_inner_expression() {
            if self.binding_arg(id.name.as_str(), id.span, owner, args) == BoundArg::Spread {
                return BoundArg::Spread;
            }
        }
        BoundArg::Missing
    }

    // Keep an unread argument's source until a helper actually consumes it.
    pub(super) fn argument_value(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &mut Arguments,
    ) -> BoundArg {
        self.argument_value_at(expr, owner, args, 0)
    }

    pub(super) fn argument_value_at(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &mut Arguments,
        depth: usize,
    ) -> BoundArg {
        if let Some(span) = self.value(expr, owner, args, depth) {
            return BoundArg::Known(span);
        }
        if self.spread_or_missing(expr, owner, args) == BoundArg::Spread {
            return BoundArg::Spread;
        }
        let span = expr.span();
        if self.argument_sources.contains_key(&span) {
            BoundArg::Known(span)
        } else {
            BoundArg::Missing
        }
    }

    pub(super) fn bind_args(
        &self,
        local: Span,
        call_args: &[Argument<'_>],
        caller: Span,
        outer: &Arguments,
    ) -> Arguments {
        let mut captured = outer.clone();
        let limit = call_args
            .iter()
            .position(Argument::is_spread)
            .unwrap_or(call_args.len());
        let values = call_args[..limit]
            .iter()
            .map(|a| {
                a.as_expression().map_or(BoundArg::Missing, |e| {
                    self.argument_value(e, caller, &mut captured)
                })
            })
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
                let Some(expr) = arg.as_expression() else {
                    return BoundArg::Missing;
                };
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
