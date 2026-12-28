use super::{
    bindings::Runner,
    configs::{Configs, LocalFunction},
    Collector, Origin, Shape,
};
use crate::test_reliability::ConfigExport;
use no_mistakes_ts_facts::ast::module_export_name;
use oxc_ast::ast::{
    Declaration, ExportDefaultDeclarationKind, Expression, Function, ModuleExportName, Program,
    Statement,
};
use oxc_span::Span;
use std::sync::Arc;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn collect_playwright_factory(&mut self, program: &'ast Program<'ast>) {
        let start = self.locations.len();
        for statement in &program.body {
            match statement {
                Statement::ExportDeclaration(export) => match &export.declaration {
                    Declaration::FunctionDeclaration(function) => {
                        let name = function.name().map_or("", |name| name.as_str());
                        self.declared_factory(name, function);
                    }
                    Declaration::VariableDeclaration(declaration) => {
                        for binding in &declaration.declarations {
                            let Some((id, init)) = binding
                                .id
                                .get_binding_identifier()
                                .zip(binding.init.as_ref())
                            else {
                                continue;
                            };
                            let function = self.local_function(init);
                            // Passing a const function to another call can change its
                            // properties, but cannot replace its body.
                            let changed = !declaration.kind.is_const()
                                || function.is_none()
                                    && id
                                        .symbol_id
                                        .get()
                                        .is_some_and(|symbol| self.is_symbol_changed(symbol));
                            self.factory(id.name.as_str(), function, Some(init), changed);
                        }
                    }
                    _ => {}
                },
                Statement::ExportDefaultDeclaration(export) => {
                    if let ExportDefaultDeclarationKind::FunctionDeclaration(function) =
                        &export.declaration
                    {
                        self.declared_factory("default", function);
                    } else if let Some(expression) = export.declaration.as_expression() {
                        self.factory(
                            "default",
                            self.local_function(expression),
                            Some(expression),
                            false,
                        );
                    }
                }
                Statement::ExportNamedDeclaration(export) => {
                    for specifier in &export.specifiers {
                        if let ModuleExportName::IdentifierReference(local) = &specifier.local {
                            let name = module_export_name(&specifier.exported);
                            let function = self.named_function(local);
                            self.factory(
                                &name,
                                function,
                                self.bindings.constant_initializer(local),
                                function.is_none()
                                    && self
                                        .bindings
                                        .symbol(local)
                                        .is_some_and(|symbol| self.is_symbol_changed(symbol)),
                            );
                        }
                    }
                }
                _ => {}
            }
        }
        for location in &mut self.locations[start..] {
            location.origin = Origin::PlaywrightFactory;
        }
    }

    fn declared_factory(&mut self, name: &str, function: &'ast Function<'ast>) {
        let changed = function
            .id
            .as_ref()
            .and_then(|id| id.symbol_id.get())
            .is_some_and(|id| self.bindings.semantic.scoping().symbol_is_mutated(id));
        self.factory(name, Some(LocalFunction::Function(function)), None, changed);
    }

    /// Preserve standalone Playwright factory checks. Defer opaque parts and
    /// other exports until a config identifies the runner and the export.
    fn factory(
        &mut self,
        name: &str,
        function: Option<LocalFunction<'ast>>,
        value: Option<&'ast Expression<'ast>>,
        changed: bool,
    ) {
        for runner in [Runner::Playwright, Runner::Vitest] {
            let vitest = runner == Runner::Vitest;
            let (configs, expression) = match (function, value, changed) {
                (Some(function), _, true) => (function.unread_configs(), None),
                (Some(function), _, false) => (
                    self.returned_configs(function, runner),
                    function.single_return(),
                ),
                (None, Some(value), true) => (Configs::unread(value), None),
                (None, Some(value), false) => (
                    self.with_post_writes(|| self.configs(value, runner)),
                    Some(value),
                ),
                (None, None, _) => return,
            };
            let export = Arc::new(ConfigExport {
                name: name.into(),
                vitest,
                called: function.is_some(),
            });
            let start = self.locations.len();
            self.config_value(expression, &configs, runner);
            for entry in &mut self.locations[start..] {
                if vitest || function.is_none() || matches!(entry.shape, Shape::UnreadRetry(..)) {
                    entry.factory = Some(Arc::clone(&export));
                }
            }
            let mut marker = self.location(Shape::ReadFactory, Span::default(), None);
            marker.factory = Some(export);
            self.locations.push(marker);
        }
    }
}
