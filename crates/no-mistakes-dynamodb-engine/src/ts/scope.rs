use super::visit::TsCollector;
use oxc_ast::ast::{BindingPattern, FormalParameters};

impl<'a> TsCollector<'a> {
    pub(super) fn with_function_scope(
        &mut self,
        params: &FormalParameters<'a>,
        walk_fn: impl FnOnce(&mut Self),
    ) {
        let saved_consts = self.consts.clone();
        let saved_commands = self.command_vars.clone();
        for param in &params.items {
            self.clear_pattern_bindings(&param.pattern);
        }
        if let Some(rest) = &params.rest {
            self.clear_pattern_bindings(&rest.rest.argument);
        }
        walk_fn(self);
        self.consts = saved_consts;
        self.command_vars = saved_commands;
    }

    fn clear_pattern_bindings(&mut self, pattern: &BindingPattern<'_>) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                self.consts.remove(id.name.as_str());
                self.command_vars.remove(id.name.as_str());
            }
            BindingPattern::ObjectPattern(obj) => {
                for prop in &obj.properties {
                    self.clear_pattern_bindings(&prop.value);
                }
                if let Some(rest) = &obj.rest {
                    self.clear_pattern_bindings(&rest.argument);
                }
            }
            BindingPattern::ArrayPattern(arr) => {
                for elem in arr.elements.iter().flatten() {
                    self.clear_pattern_bindings(elem);
                }
                if let Some(rest) = &arr.rest {
                    self.clear_pattern_bindings(&rest.argument);
                }
            }
            BindingPattern::AssignmentPattern(assign) => {
                self.clear_pattern_bindings(&assign.left);
            }
        }
    }
}
