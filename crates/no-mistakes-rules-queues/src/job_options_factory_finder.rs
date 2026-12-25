//! Finds the one `new Queue(...)` of a factory body and reads its defaults.
use super::super::super::extract_model::{
    FactoryBodyDefaults, JobOptionEvidence, RetentionEvidence,
};
use super::super::super::extract_visitor::QueueVisitor;
use super::super::defaults::{queue_defaults_with_flag, queue_options_argument};
use super::options::inspect_options_object;
use super::params::Params;
use super::writes::Effects;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, CallExpression, Class, Expression,
    FormalParameters, Function, NewExpression,
};
use oxc_ast_visit::{walk, Visit};

pub(super) fn inspect_body<'a>(
    visitor: &QueueVisitor<'a>,
    params: &FormalParameters<'a>,
    visit: impl FnOnce(&mut QueueNewFinder<'a, '_>),
) -> Option<FactoryBodyDefaults> {
    let params = Params::read(params, &visitor.object_bindings);
    let mut finder = QueueNewFinder {
        visitor,
        params: &params,
        count: 0,
        effects: Effects::default(),
        result: None,
    };
    visit(&mut finder);
    let result = finder.result.filter(|_| finder.count == 1)?;
    Some(if finder.effects.reach_options() {
        FactoryBodyDefaults::unread()
    } else {
        result
    })
}

fn read_new_defaults(
    visitor: &QueueVisitor<'_>,
    new_expr: &NewExpression<'_>,
    params: &Params,
    effects: &mut Effects,
) -> FactoryBodyDefaults {
    let known = |evidence, passthrough| FactoryBodyDefaults {
        evidence,
        passthrough,
        settled: RetentionEvidence::default(),
    };
    let Some(arg) = queue_options_argument(new_expr) else {
        return known(JobOptionEvidence::default(), None);
    };
    let Some(expr) = arg.as_expression().map(Expression::get_inner_expression) else {
        return FactoryBodyDefaults::unread();
    };
    effects.note_options(expr, params, &visitor.object_bindings);
    if let Some(passthrough) = params.options(expr) {
        return known(JobOptionEvidence::default(), Some(passthrough));
    }
    let own = queue_defaults_with_flag(expr, &visitor.object_bindings).1;
    let mut body = match expr {
        Expression::ObjectExpression(object) => {
            let (evidence, passthrough) = inspect_options_object(visitor, object, params);
            known(evidence, passthrough)
        }
        _ => known(own.clone(), None),
    };
    body.settled = settled(&body, own.retention);
    body
}

/// The retention values that no call can change. `own` is what the row of the
/// `new Queue(...)` itself is judged by.
fn settled(body: &FactoryBodyDefaults, mut own: RetentionEvidence) -> RetentionEvidence {
    if body.passthrough.is_none() && !body.evidence.open {
        return body.evidence.retention.clone();
    }
    own.forget_unknown();
    if let Some(passed) = &body.passthrough {
        own.absorb(&passed.after, false);
    }
    own
}

pub(super) struct QueueNewFinder<'a, 'b> {
    visitor: &'b QueueVisitor<'a>,
    params: &'b Params,
    count: usize,
    effects: Effects,
    result: Option<FactoryBodyDefaults>,
}

impl<'a> Visit<'a> for QueueNewFinder<'a, '_> {
    fn visit_new_expression(&mut self, new_expr: &NewExpression<'a>) {
        if self.visitor.is_queue_constructor(&new_expr.callee) {
            self.count += 1;
            self.result = Some(read_new_defaults(
                self.visitor,
                new_expr,
                self.params,
                &mut self.effects,
            ));
        }
        walk::walk_new_expression(self, new_expr);
    }
    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        self.effects.note_assignment(&assign.left);
        walk::walk_assignment_expression(self, assign);
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.effects.note_call(call);
        walk::walk_call_expression(self, call);
    }
    fn visit_function(&mut self, _func: &Function<'a>, _flags: oxc_syntax::scope::ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _arrow: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _class: &Class<'a>) {}
}
