use super::{bindings::Runner, configs::Configs, Collector, Origin, Shape};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Declaration, ExportDefaultDeclarationKind, Expression, Function, Program, Statement,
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
                        self.factory_function(name, function);
                    }
                    Declaration::VariableDeclaration(declaration)
                        if declaration.kind.is_const() =>
                    {
                        for binding in &declaration.declarations {
                            let name = binding.id.get_identifier_name();
                            if let Some((name, init)) = name.zip(binding.init.as_ref()) {
                                self.factory_expression(name.as_str(), init);
                            }
                        }
                    }
                    _ => {}
                },
                Statement::ExportDefaultDeclaration(export) => {
                    if let ExportDefaultDeclarationKind::FunctionDeclaration(function) =
                        &export.declaration
                    {
                        self.factory_function("default", function);
                    } else if let Some(expression) = export.declaration.as_expression() {
                        self.factory_expression("default", expression);
                    }
                }
                _ => {}
            }
        }
        for location in &mut self.locations[start..] {
            location.origin = Origin::PlaywrightFactory;
        }
    }

    fn factory_expression(&mut self, name: &str, expression: &'ast Expression<'ast>) {
        match unwrap_ts_wrappers(expression) {
            Expression::ArrowFunctionExpression(arrow) => {
                let configs = match arrow.get_expression() {
                    Some(value) => self.configs(value, Runner::Playwright),
                    None => self.returned_configs(arrow.get_function_body(), Runner::Playwright),
                };
                self.factory(name, &configs);
            }
            Expression::FunctionExpression(function) => self.factory_function(name, function),
            _ => {}
        }
    }

    fn factory_function(&mut self, name: &str, function: &'ast Function<'ast>) {
        let configs = self.returned_configs(function.body.as_deref(), Runner::Playwright);
        self.factory(name, &configs);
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
            .filter(|location| !matches!(location.shape, Shape::UnreadRetry(_)));
        self.locations.extend(read);
        if self.locations.len() == start + all {
            let mut whole = self.location(Shape::ReadFactory, Span::default(), None);
            whole.factory = Some(name.into());
            self.locations.push(whole);
        }
    }
}
