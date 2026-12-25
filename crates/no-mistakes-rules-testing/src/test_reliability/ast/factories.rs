use super::{
    bindings::Runner,
    configs::{Configs, LocalFunction},
    Collector, Origin, Shape,
};
use no_mistakes_ts_facts::ast::module_export_name;
use oxc_ast::ast::{
    Declaration, ExportDefaultDeclarationKind, ModuleExportName, Program, Statement,
};
use oxc_span::Span;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn collect_playwright_factory(&mut self, program: &'ast Program<'ast>) {
        let start = self.locations.len();
        for statement in &program.body {
            match statement {
                Statement::ExportDeclaration(export) => match &export.declaration {
                    Declaration::FunctionDeclaration(function) => {
                        let name = function.name().map_or("", |name| name.as_str());
                        self.factory_function(name, Some(LocalFunction::Function(function)));
                    }
                    Declaration::VariableDeclaration(declaration)
                        if declaration.kind.is_const() =>
                    {
                        for binding in &declaration.declarations {
                            let name = binding.id.get_identifier_name();
                            if let Some((name, init)) = name.zip(binding.init.as_ref()) {
                                self.factory_function(name.as_str(), self.local_function(init));
                            }
                        }
                    }
                    _ => {}
                },
                Statement::ExportDefaultDeclaration(export) => {
                    if let ExportDefaultDeclarationKind::FunctionDeclaration(function) =
                        &export.declaration
                    {
                        let function = LocalFunction::Function(function);
                        self.factory_function("default", Some(function));
                    } else if let Some(expression) = export.declaration.as_expression() {
                        self.factory_function("default", self.local_function(expression));
                    }
                }
                Statement::ExportNamedDeclaration(export) => {
                    for specifier in &export.specifiers {
                        if let ModuleExportName::IdentifierReference(local) = &specifier.local {
                            let name = module_export_name(&specifier.exported);
                            self.factory_function(&name, self.named_function(local));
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

    fn factory_function(&mut self, name: &str, function: Option<LocalFunction<'ast>>) {
        if let Some(function) = function {
            let configs = self.returned_configs(function, Runner::Playwright);
            self.factory(name, &configs);
        }
    }

    /// Records what the function sets. An unread part is reported where a config
    /// calls the function, because the module may export other functions too.
    fn factory(&mut self, name: &str, configs: &Configs<'ast>) {
        let start = self.locations.len();
        self.playwright_config(configs);
        let found = self.locations.split_off(start);
        let all = found.len();
        let read = found
            .into_iter()
            .filter(|location| !matches!(location.shape, Shape::UnreadRetry(..)));
        self.locations.extend(read);
        if self.locations.len() == start + all {
            let mut whole = self.location(Shape::ReadFactory, Span::default(), None);
            whole.factory = Some(name.into());
            self.locations.push(whole);
        }
    }
}
