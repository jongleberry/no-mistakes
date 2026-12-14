use super::visit::TsCollector;
use oxc_ast::ast::FormalParameters;

impl<'a> TsCollector<'a> {
    pub(super) fn with_function_scope(
        &mut self,
        params: &FormalParameters<'a>,
        walk_fn: impl FnOnce(&mut Self),
    ) {
        let saved_consts = self.consts.clone();
        let saved_commands = self.command_vars.clone();
        let patterns = params
            .items
            .iter()
            .map(|param| &param.pattern)
            .chain(params.rest.iter().map(|rest| &rest.rest.argument));
        for id in patterns.flat_map(|pattern| pattern.get_binding_identifiers()) {
            self.consts.remove(id.name.as_str());
            self.command_vars.remove(id.name.as_str());
        }
        walk_fn(self);
        self.consts = saved_consts;
        self.command_vars = saved_commands;
    }
}
