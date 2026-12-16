use super::imports::{is_client_symbol, map_command_symbol, TsDynamoImports};
use super::literals::{line_for_offset, unwrap_ast};
use super::member_callee_path;
use super::visit::TsCollector;
use oxc_ast::ast::{CallExpression, Expression, ImportDeclaration, ImportDeclarationSpecifier};

impl TsDynamoImports {
    pub(super) fn collect_candidates(&mut self, decl: &ImportDeclaration<'_>) {
        for spec in decl.specifiers.iter().flatten() {
            if let ImportDeclarationSpecifier::ImportSpecifier(named) = spec {
                let name = named.imported.name();
                if map_command_symbol(&name).is_some() {
                    self.possible_commands.insert(named.local.name.to_string());
                }
            }
        }
    }

    fn client_class(&self, expr: &Expression<'_>) -> bool {
        match expr {
            Expression::Identifier(id) => self.client_classes.contains(id.name.as_str()),
            Expression::StaticMemberExpression(m) => {
                matches!(&m.object, Expression::Identifier(id) if self.namespaces.contains(id.name.as_str()))
                    && is_client_symbol(m.property.name.as_str())
            }
            _ => false,
        }
    }
}

pub(super) fn is_client_init(expr: &Expression<'_>, imports: &TsDynamoImports) -> bool {
    match unwrap_ast(expr) {
        Expression::NewExpression(new) => imports.client_class(&new.callee),
        Expression::CallExpression(call) => matches!(&call.callee,
            Expression::StaticMemberExpression(m) if m.property.name == "from" && imports.client_class(&m.object)),
        _ => false,
    }
}

impl<'a> TsCollector<'a> {
    pub(super) fn command_candidate(&self, arg: &Expression<'_>) -> bool {
        match unwrap_ast(arg) {
            Expression::Identifier(id) => !self.lookup_command_var(id.name.as_str()).is_empty(),
            Expression::NewExpression(new) => match &new.callee {
                Expression::Identifier(id) => {
                    let name = id.name.as_str();
                    self.imports.resolve_command_name(name).is_some()
                        || self.imports.possible_commands.contains(name)
                        || map_command_symbol(name).is_some()
                }
                Expression::StaticMemberExpression(m) => {
                    map_command_symbol(m.property.name.as_str()).is_some()
                }
                _ => false,
            },
            _ => false,
        }
    }

    pub(super) fn handle_send(
        &mut self,
        call: &CallExpression<'a>,
        receiver: &Expression<'a>,
    ) -> bool {
        let receiver = unwrap_ast(receiver);
        let wrapper = member_callee_path(receiver)
            .filter(|name| self.imports.custom_wrappers.contains(name))
            .or_else(|| {
                member_callee_path(&call.callee)
                    .filter(|name| self.imports.custom_wrappers.contains(name))
            });
        let trusted = wrapper.is_some()
            || is_client_init(receiver, &self.imports)
            || matches!(receiver, Expression::Identifier(id) if self.lookup_client_var(id.name.as_str()));
        let arg = call.arguments.first().and_then(|a| a.as_expression());
        if trusted && arg.is_some_and(|arg| self.record_command_arg(call, arg, wrapper)) {
            return true;
        }
        if trusted || arg.is_some_and(|arg| self.command_candidate(arg)) {
            self.unresolved_send_lines
                .push(line_for_offset(self.source, call.span.start as usize));
        }
        false
    }
}
