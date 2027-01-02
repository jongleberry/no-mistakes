//! Recover possible targets at a use without treating an uncertain write
//! as definite. Keep the selected path so sibling properties stay inactive.
use super::{
    choices::{step_keys, Choice, Step, WalkState},
    reach::Pending,
    resolve::Arguments,
    Timing, When,
};
use crate::react_traits::analyze::components::react_callee_name;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_span::{GetSpan, Span};

impl Timing<'_> {
    pub(super) fn lost(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &Arguments,
        pending: &mut Pending,
    ) {
        self.lost_when(expr, owner, args, When::Unknown, pending);
    }

    pub(super) fn lost_when(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &Arguments,
        when: When,
        pending: &mut Pending,
    ) {
        self.lost_path(expr, owner, args, Vec::new(), when, pending);
    }

    pub(super) fn lost_path(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &Arguments,
        path: Vec<Option<&str>>,
        when: When,
        pending: &mut Pending,
    ) {
        let steps = path.into_iter().map(Step::Member).collect();
        let initial = Choice::Expr(expr, owner, steps, args.clone());
        self.run_lost(initial, when, pending);
    }

    pub(super) fn lost_binding(
        &self,
        span: Span,
        owner: Span,
        args: &Arguments,
        path: Vec<Option<&str>>,
        when: When,
        pending: &mut Pending,
    ) {
        let steps = path.into_iter().map(Step::Member).collect();
        let initial = Choice::Span(span, owner, steps, args.clone());
        self.run_lost(initial, when, pending);
    }

    fn run_lost(&self, initial: Choice<'_>, when: When, pending: &mut Pending) {
        let mut state = WalkState::new(initial, when);
        if self.walk_choices(&mut state, None, pending).is_none() && when != When::Deferred {
            pending.incomplete = true;
        }
    }

    pub(super) fn lost_call(
        &self,
        call: &CallExpression<'_>,
        owner: Span,
        args: &Arguments,
        when: When,
        pending: &mut Pending,
    ) -> bool {
        let target_when = when.min(When::Unknown);
        let initial = Choice::Expr(&call.callee, owner, Vec::new(), args.clone());
        let mut state = WalkState::new(initial, target_when);
        if self
            .walk_choices(&mut state, Some((call, owner, args)), pending)
            .is_none()
        {
            if when != When::Deferred {
                pending.incomplete = true;
            }
            return false;
        }
        state.all_known && state.pushed > 0
    }

    fn walk_choices<'b>(
        &'b self,
        state: &mut WalkState<'b>,
        call_ctx: Option<(&'b CallExpression<'b>, Span, &Arguments)>,
        pending: &mut Pending,
    ) -> Option<()> {
        while let Some(choice) = state.choices.pop() {
            match choice {
                Choice::Span(span, owner, steps, args) => {
                    let key = (true, span, owner, step_keys(&steps), args.clone());
                    if steps.len() > 32 || !state.seen.insert(key) {
                        continue;
                    }
                    for &old in self.ambiguous.get(&span).into_iter().flatten() {
                        state.schedule(Choice::Span(old, owner, steps.clone(), args.clone()))?;
                    }
                    if let Some((scope, source)) = self.binding_source(span) {
                        state.schedule(Choice::Expr(source, scope, steps, args))?;
                    } else if self.params.contains_key(&span)
                        || self.instances.classes.contains_key(&span)
                        || self.members.contains_key(&span)
                        || self.instances.sites.contains_key(&span)
                    {
                        self.follow_candidate(span, args, steps, state, call_ctx, pending)?;
                    } else {
                        state.all_known = false;
                    }
                }
                Choice::Expr(expr, owner, mut steps, args) => {
                    let expr = expr.get_inner_expression();
                    let key = (false, expr.span(), owner, step_keys(&steps), args.clone());
                    if steps.len() > 32 || !state.seen.insert(key) {
                        continue;
                    }
                    let mut captured = args.clone();
                    if let Some(span) = self.resolve(expr, owner, &mut captured) {
                        self.follow_candidate(span, captured, steps, state, call_ctx, pending)?;
                        continue;
                    }
                    if let Some(member) = expr.as_member_expression() {
                        let name = member.static_property_name().and_then(|k| k.as_str());
                        steps.push(Step::Member(name));
                        state.schedule(Choice::Expr(member.object(), owner, steps, args))?;
                        continue;
                    }
                    self.expand_expr(expr, owner, steps, args, state)?;
                }
            }
        }
        Some(())
    }

    fn expand_expr<'b>(
        &'b self,
        expr: &'b Expression<'b>,
        owner: Span,
        mut steps: Vec<Step<'b>>,
        args: Arguments,
        state: &mut WalkState<'b>,
    ) -> Option<()> {
        match expr {
            Expression::ThisExpression(_) => match self.enclosing_class(owner) {
                Some(class) => state.schedule(Choice::Span(class, owner, steps, args))?,
                None => state.all_known = false,
            },
            Expression::Identifier(id) => {
                match self.binding(id.name.as_str(), id.span, owner, &args) {
                    Some(span) => state.schedule(Choice::Span(span, owner, steps, args))?,
                    None => state.all_known = false,
                }
            }
            Expression::ConditionalExpression(choice) => {
                state.schedule(Choice::Expr(
                    &choice.consequent,
                    owner,
                    steps.clone(),
                    args.clone(),
                ))?;
                state.schedule(Choice::Expr(&choice.alternate, owner, steps, args))?;
            }
            Expression::LogicalExpression(choice) => {
                state.schedule(Choice::Expr(
                    &choice.left,
                    owner,
                    steps.clone(),
                    args.clone(),
                ))?;
                state.schedule(Choice::Expr(&choice.right, owner, steps, args))?;
            }
            Expression::CallExpression(call) => {
                if let Some(arg) = (react_callee_name(&call.callee) == Some("useCallback"))
                    .then(|| call.arguments.first().and_then(Argument::as_expression))
                    .flatten()
                {
                    state.schedule(Choice::Expr(arg, owner, steps, args))?;
                } else if let Some(init) = self.initializer(call) {
                    steps.push(Step::InitCall);
                    state.schedule(Choice::Expr(init, owner, steps, args))?;
                } else {
                    steps.push(Step::Call(call, owner, args.clone()));
                    state.schedule(Choice::Expr(&call.callee, owner, steps, args))?;
                }
            }
            _ => state.all_known = false,
        }
        Some(())
    }
}
