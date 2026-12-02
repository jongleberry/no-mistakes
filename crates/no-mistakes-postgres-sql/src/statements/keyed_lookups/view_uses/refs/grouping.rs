use super::{qualified, Audit};
use sqlparser::ast::Expr;

impl Audit {
    pub(super) fn inspect_group_alias(&mut self, name: &str, expr: *const Expr) -> bool {
        let Some(scope) = self
            .selects
            .last_mut()
            .filter(|scope| scope.group_names.contains(&expr))
        else {
            return false;
        };
        if scope.merged_using.contains_key(name) {
            return false;
        }
        if !scope.known_columns.contains(name) && scope.inputs > scope.known_inputs {
            for output in scope.join_outputs.values() {
                qualified::record_output_column(output, name, &mut self.candidates);
            }
            scope.unqualified_columns.insert(name.to_owned());
        }
        true
    }
}
