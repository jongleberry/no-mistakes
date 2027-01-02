//! Advance a resolved candidate through queued member reads, factory calls,
//! and `useMemo`/`useState` initializer calls while keeping uncertainty intact.
use super::{
    choices::{Choice, Step, WalkState},
    reach::Pending,
    resolve::Arguments,
    Timing, When,
};
use oxc_ast::ast::CallExpression;
use oxc_span::Span;

enum MemberStep {
    Continue(Span),
    EmitCurrent,
    Done,
}

impl Timing<'_> {
    pub(super) fn follow_candidate<'b>(
        &'b self,
        mut span: Span,
        mut captured: Arguments,
        mut steps: Vec<Step<'b>>,
        state: &mut WalkState<'b>,
        call_ctx: Option<(&'b CallExpression<'b>, Span, &Arguments)>,
        pending: &mut Pending,
    ) -> Option<()> {
        while let Some(step) = steps.pop() {
            match step {
                Step::Member(key) => {
                    match self.follow_member(span, key, &mut captured, &steps, state, pending)? {
                        MemberStep::Continue(target) => span = target,
                        MemberStep::EmitCurrent => break,
                        MemberStep::Done => return Some(()),
                    }
                }
                Step::InitCall => {
                    let Some(returns) = self.returns.get(&span) else {
                        state.all_known = false;
                        return Some(());
                    };
                    for result in returns {
                        state.schedule(Choice::Expr(
                            result,
                            span,
                            steps.clone(),
                            captured.clone(),
                        ))?;
                    }
                    return Some(());
                }
                Step::Call(call, call_owner, call_args) => {
                    let Some(returns) = self.returns.get(&span) else {
                        state.all_known = false;
                        return Some(());
                    };
                    let bound = self.bind_call_for(
                        span,
                        (call, call_owner, &call_args),
                        &captured,
                        state.target_when,
                        pending,
                    );
                    for result in returns {
                        state.schedule(Choice::Expr(result, span, steps.clone(), bound.clone()))?;
                    }
                    return Some(());
                }
            }
        }
        self.emit_candidate(span, captured, state, call_ctx, pending);
        Some(())
    }

    fn follow_member<'b>(
        &'b self,
        span: Span,
        key: Option<&'b str>,
        captured: &mut Arguments,
        steps: &[Step<'b>],
        state: &mut WalkState<'b>,
        pending: &mut Pending,
    ) -> Option<MemberStep> {
        let site_class = self.instance_class(span, captured, 0);
        if let Some(class) =
            site_class.or_else(|| self.instances.classes.contains_key(&span).then_some(span))
        {
            let Some(name) = key else {
                state.all_known = false;
                return Some(MemberStep::EmitCurrent);
            };
            let method = self.class_member(class, name, captured, 0);
            if !self.has_assigned_member(class, name, captured, true) {
                if let Some(method) = method {
                    return Some(MemberStep::Continue(method));
                }
            } else {
                if let Some(method) = method {
                    state.schedule(Choice::Span(
                        method,
                        class,
                        steps.to_vec(),
                        captured.clone(),
                    ))?;
                }
                let sources = if site_class.is_some() {
                    self.ctor_member_sources(span, class, name, captured)
                } else {
                    self.class_ctor_expr_sources(class, name, captured)
                };
                if let Some(sources) = sources {
                    for (scope, expr, bound) in sources {
                        state.schedule(Choice::Expr(expr, scope, steps.to_vec(), bound))?;
                    }
                    return Some(MemberStep::Done);
                }
            }
            state.all_known = false;
            if state.target_when != When::Deferred && self.selectable(class, Some(name), captured) {
                pending.incomplete = true;
            }
            return Some(MemberStep::Done);
        }
        let Some(members) = self.members.get(&span) else {
            state.all_known = false;
            return Some(MemberStep::EmitCurrent);
        };
        let Some(member) = key.and_then(|name| members.get(name)) else {
            state.all_known = false;
            return Some(MemberStep::Done);
        };
        if let Some(value) = self.resolve(member, span, captured) {
            return Some(MemberStep::Continue(value));
        }
        state.schedule(Choice::Expr(member, span, steps.to_vec(), captured.clone()))?;
        Some(MemberStep::Done)
    }

    fn emit_candidate<'b>(
        &'b self,
        span: Span,
        mut captured: Arguments,
        state: &mut WalkState<'b>,
        call_ctx: Option<(&'b CallExpression<'b>, Span, &Arguments)>,
        pending: &mut Pending,
    ) {
        let target = self.instance_class(span, &mut captured, 0).unwrap_or(span);
        if let Some((call, call_owner, call_args)) = call_ctx {
            if self.params.contains_key(&target) {
                let bound = self.bind_call_for(
                    target,
                    (call, call_owner, call_args),
                    &captured,
                    state.target_when,
                    pending,
                );
                pending.push((target, bound, state.target_when));
                state.pushed += 1;
                return;
            }
            state.all_known = false;
        }
        pending.push((target, captured, state.target_when));
        state.pushed += 1;
    }
}
