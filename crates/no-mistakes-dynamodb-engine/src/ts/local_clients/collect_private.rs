/// The object and `#name` of a private-field target, through TS wrappers.
fn private_target<'s, 'a>(
    target: &'s AssignmentTarget<'a>,
) -> Option<(&'s Expression<'a>, String)> {
    let mut expr = match target {
        AssignmentTarget::PrivateFieldExpression(p) => {
            return Some((&p.object, format!("#{}", p.field.name.as_str())));
        }
        AssignmentTarget::TSAsExpression(a) => &a.expression,
        AssignmentTarget::TSSatisfiesExpression(s) => &s.expression,
        AssignmentTarget::TSNonNullExpression(n) => &n.expression,
        AssignmentTarget::TSTypeAssertion(t) => &t.expression,
        _ => return None,
    };
    loop {
        expr = match unwrap_keep_non_null(expr) {
            Expression::TSNonNullExpression(n) => &n.expression,
            Expression::PrivateFieldExpression(p) => {
                return Some((&p.object, format!("#{}", p.field.name.as_str())));
            }
            _ => return None,
        };
    }
}

impl Collector<'_> {
    /// Destructuring and `for` targets store a value that is not tracked.
    fn record_untracked_private_write(&mut self, target: &AssignmentTarget<'_>) {
        if let Some((object, name)) = private_target(target) {
            let write = ClassFieldWrite {
                value: None,
                reaching: None,
                unsafe_op: true,
            };
            self.push_class_field_write(object, name, true, write);
        }
    }
}
