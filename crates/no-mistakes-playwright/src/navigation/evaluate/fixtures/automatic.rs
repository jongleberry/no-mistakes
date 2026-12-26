use super::{Evaluator, Expr, Site, Value};

impl Evaluator<'_> {
    pub(super) fn is_automatic(&mut self, value: Site) -> bool {
        if matches!(
            self.expression(value.0, value.1),
            Expr::Function(_) | Expr::Text(_) | Expr::Undefined | Expr::Object(_)
        ) {
            return false;
        }
        self.eval(value.0, value.1).iter().any(|fixture| {
            let Value::Array(array) = fixture else {
                return false;
            };
            let Some(options) = self.fixture_options(array) else {
                return false;
            };
            let auto = self.intern("auto");
            self.member(&options, auto).iter().any(|value| match value {
                Value::Undefined | Value::Falsy => false,
                Value::Text(text) => self.texts[text as usize] != "false",
                _ => true,
            })
        })
    }
}
