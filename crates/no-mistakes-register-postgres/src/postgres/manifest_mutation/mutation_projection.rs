use super::{unwrap_ts_wrappers, Expression};
pub(super) fn copy_receiver(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(_) => true,
        Expression::CallExpression(call) => {
            let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&call.callee) else {
                return false;
            };
            matches!(
                m.property.name.as_str(),
                "slice"
                    | "map"
                    | "filter"
                    | "flatMap"
                    | "concat"
                    | "toSorted"
                    | "toReversed"
                    | "toSpliced"
                    | "with"
            )
        }
        _ => false,
    }
}

use super::{links::Links, shape::Shape, Scoping};
impl Links {
    pub fn independent(&self, e: &Expression<'_>, s: &Scoping) -> bool {
        let Expression::CallExpression(c) = unwrap_ts_wrappers(e) else {
            return false;
        };
        if !matches!(unwrap_ts_wrappers(&c.callee),Expression::StaticMemberExpression(m) if m.property.name=="map")
        {
            return false;
        }
        let Some(Expression::ArrowFunctionExpression(cb)) =
            c.arguments.first().and_then(|a| a.as_expression())
        else {
            return false;
        };
        matches!(
            cb.get_expression().map(unwrap_ts_wrappers),
            Some(Expression::ObjectExpression(_))
        ) && matches!(self.shape(e,s).element(),Shape::Object(fields) if fields.values().all(Shape::scalar))
    }
}
