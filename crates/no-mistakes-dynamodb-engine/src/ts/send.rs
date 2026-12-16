use super::imports::{is_client_symbol, map_command_symbol, TsDynamoImports};
use super::literals::{line_for_offset, unwrap_ast};
use super::member_callee_path;
use super::visit::TsCollector;
use oxc_ast::ast::{CallExpression, Expression, ImportDeclaration, ImportDeclarationSpecifier};

impl TsDynamoImports {
    pub(super) fn collect_candidates(&mut self, decl: &ImportDeclaration<'_>) {
        for spec in decl.specifiers.iter().flatten() {
            if let ImportDeclarationSpecifier::ImportDefaultSpecifier(default) = spec {
                if let Some(source) = decl.source.value.as_str().filter(|s| s.starts_with('.')) {
                    self.local_factories.insert(
                        default.local.name.to_string(),
                        (source.to_owned(), "default".to_owned()),
                    );
                }
            }
            if let ImportDeclarationSpecifier::ImportSpecifier(named) = spec {
                let name = named.imported.name();
                if let Some(source) = decl.source.value.as_str().filter(|s| s.starts_with('.')) {
                    self.local_factories.insert(
                        named.local.name.to_string(),
                        (source.to_owned(), name.to_string()),
                    );
                }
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
    // Module-level CommonJS bindings are imports too. Only inner scopes hide them.
    pub(super) fn import_shadowed(&self, name: &str) -> bool {
        self.command_var_scopes
            .iter()
            .skip(1)
            .any(|scope| scope.contains_key(name))
    }

    pub(super) fn metadata_command(&self, arg: &Expression<'_>) -> bool {
        let Expression::NewExpression(new) = unwrap_ast(arg) else {
            return false;
        };
        match unwrap_ast(&new.callee) {
            Expression::Identifier(id) => {
                !self.import_shadowed(id.name.as_str())
                    && self.imports.metadata_commands.contains(id.name.as_str())
            }
            Expression::StaticMemberExpression(m) => {
                super::metadata::is_non_item(m.property.name.as_str())
                    && matches!(&m.object,Expression::Identifier(ns) if !self.import_shadowed(ns.name.as_str()) && self.imports.namespaces.contains(ns.name.as_str()))
            }
            _ => false,
        }
    }

    pub(super) fn bind_parameters(
        &mut self,
        params: &oxc_ast::ast::FormalParameters<'_>,
        named: bool,
    ) {
        use oxc_ast::ast::{BindingPattern, TSType, TSTypeName};
        let patterns = params
            .items
            .iter()
            .map(|param| &param.pattern)
            .chain(params.rest.iter().map(|rest| &rest.rest.argument));
        for id in patterns.flat_map(|pattern| pattern.get_binding_identifiers()) {
            let name = id.name.as_str().to_owned();
            self.bind_local_const(name.clone(), super::literals::StaticExpr::Dynamic);
            self.bind_command_var(name.clone(), Vec::new());
            self.bind_client_var(name, false);
        }
        for (position, param) in params.items.iter().enumerate() {
            let BindingPattern::BindingIdentifier(id) = &param.pattern else {
                continue;
            };
            let Some(TSType::TSTypeReference(reference)) =
                param.type_annotation.as_ref().map(|a| &a.type_annotation)
            else {
                continue;
            };
            if matches!(&reference.type_name, TSTypeName::IdentifierReference(name)
                if self.imports.client_classes.contains(name.name.as_str()))
            {
                self.bind_client_var(id.name.to_string(), true);
                // Inferred wrappers interpret argument zero as request input.
                // An injected SDK client cannot supply that input.
                if named && position == 0 {
                    self.current_fn = None;
                }
            }
        }
    }

    pub(super) fn command_candidate(&self, arg: &Expression<'_>) -> bool {
        match unwrap_ast(arg) {
            Expression::Identifier(id) => self
                .lookup_command_var(id.name.as_str())
                .iter()
                .any(|(kind, _)| matches!(kind, super::metadata::CommandKind::Item(_))),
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
        // A known metadata request has no item-access policy. Leave its
        // nested arguments to the normal visitor.
        if trusted && arg.is_some_and(|arg| self.metadata_command(arg)) {
            return false;
        }
        if trusted && arg.is_some_and(|arg| self.record_command_arg(call, arg, wrapper)) {
            return true;
        }
        if trusted || arg.is_some_and(|arg| self.command_candidate(arg)) {
            self.unresolved_send_lines
                .push(line_for_offset(self.source, call.span.start as usize));
        } else if let Some(arg) = arg {
            self.record_factory_pair(call, receiver, arg);
        }
        false
    }
}
