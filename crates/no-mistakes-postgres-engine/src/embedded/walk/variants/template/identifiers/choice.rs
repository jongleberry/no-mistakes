//! A ternary of two templates that waits for imported members. Each arm is
//! its own template; the call runs exactly one of them.
use super::{
    classify_holes, unwrap_ts_wrappers, EmbeddedSqlCall, Expression, Input, ScopeVisitor, Template,
    LIMIT,
};
use crate::embedded::ImportedLiterals;
use oxc_ast::ast::UnaryOperator;
use oxc_ast_visit::Visit;

/// Defer `flag ? `..` : `..``. A ternary with no imported members, or one
/// whose test could narrow a hole, keeps the ordinary recovery.
pub(super) fn defer(visitor: &ScopeVisitor<'_>, arg: &Expression<'_>, call: &mut EmbeddedSqlCall) {
    let Expression::ConditionalExpression(branch) = unwrap_ts_wrappers(arg) else {
        return;
    };
    let mut test = unwrap_ts_wrappers(&branch.test);
    if let Expression::UnaryExpression(unary) = test {
        if unary.operator == UnaryOperator::LogicalNot {
            test = unwrap_ts_wrappers(&unary.argument);
        }
    }
    let Expression::Identifier(flag) = test else {
        return;
    };
    let arm = |expr: &Expression<'_>| {
        let Expression::TemplateLiteral(literal) = unwrap_ts_wrappers(expr) else {
            return None;
        };
        let mut reads = Reads(flag.name.as_str(), false);
        for hole in &literal.expressions {
            reads.visit_expression(hole);
        }
        if reads.1 {
            return None;
        }
        let inputs = classify_holes(visitor, literal, &mut None).ok()?;
        Some(Template::new(visitor, literal, inputs))
    };
    let (Some(mut first), Some(second)) = (arm(&branch.consequent), arm(&branch.alternate)) else {
        return;
    };
    first.alternate = Some(Box::new(second));
    let expands = |t: &Template| t.inputs.iter().any(Input::expands);
    if first.is_deferred() && (expands(&first) || first.alternate.as_deref().is_some_and(expands)) {
        call.deferred_template = Some(Box::new(first));
    }
}

struct Reads<'n>(&'n str, bool);

impl<'a> Visit<'a> for Reads<'_> {
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.1 |= id.name == self.0;
    }
}

impl Template {
    /// Render every arm, or leave the call as the walk recorded it.
    pub(super) fn render_arms(mut self, call: &mut EmbeddedSqlCall, imports: &ImportedLiterals) {
        let Some(alternate) = self.alternate.take() else {
            self.render(call, imports);
            return;
        };
        let mut first = call.clone();
        let mut second = call.clone();
        if !self.render(&mut first, imports) || !alternate.render(&mut second, imports) {
            return;
        }
        let failure = first
            .identifier_failure
            .take()
            .or_else(|| second.identifier_failure.take());
        first.variants.append(&mut second.variants);
        first
            .identifier_members
            .append(&mut second.identifier_members);
        let total = first.variants.len();
        first.identifier_failure = failure.or_else(|| {
            (total > LIMIT)
                .then(|| format!("identifier expansion has {total} members (limit {LIMIT})"))
        });
        if first.identifier_failure.is_some() {
            first.variants.clear();
            first.identifier_members.clear();
            first.sql_text = None;
        }
        *call = first;
    }
}
