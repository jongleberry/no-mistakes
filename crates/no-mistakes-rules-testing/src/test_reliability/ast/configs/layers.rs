use super::super::{bindings::Runner, literal_object, property, Collector, ConfigProperty};
use super::returns::collect_returns;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrowFunctionExpression, Expression, Function, ObjectExpression};

/// The objects that make up one configuration, in order. A later one wins.
/// Layers that cannot be read, such as an imported base, are left out.
#[derive(Default)]
pub(super) struct Layers<'ast>(Vec<&'ast ObjectExpression<'ast>>);

impl<'ast> Layers<'ast> {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn property(&self, name: &str) -> Option<ConfigProperty<'ast>> {
        self.0.iter().rev().find_map(|layer| property(layer, name))
    }

    /// The literal objects that the layers have under `name`.
    pub(super) fn nested(&self, name: &str) -> Self {
        Self(
            self.0
                .iter()
                .filter_map(|layer| literal_object(property(layer, name)?.value?))
                .collect(),
        )
    }

    pub(super) fn project_name(&self) -> Option<String> {
        let layer = self
            .0
            .iter()
            .rev()
            .find(|layer| property(layer, "name").is_some())?;
        super::project_name(layer).map(std::borrow::Cow::into_owned)
    }
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn config_layers(
        &mut self,
        expression: &'ast Expression<'ast>,
        runner: Runner,
    ) -> Layers<'ast> {
        let expression = self.resolve_const(expression);
        match unwrap_ts_wrappers(expression) {
            Expression::ArrowFunctionExpression(arrow) => return self.arrow_layers(arrow, runner),
            Expression::FunctionExpression(function) => {
                return self.function_layers(function, runner);
            }
            Expression::ConditionalExpression(branch) => {
                return Layers(
                    [&branch.consequent, &branch.alternate]
                        .into_iter()
                        .flat_map(|expression| self.config_layers(expression, runner).0)
                        .collect(),
                );
            }
            Expression::CallExpression(call) => {
                let merges = self
                    .bindings
                    .call(&call.callee)
                    .is_some_and(|(owner, members)| {
                        owner == runner
                            && matches!(
                                members.as_slice(),
                                ["defineConfig" | "defineProject" | "mergeConfig"]
                            )
                    });
                if !merges {
                    return Layers::default();
                }
                return Layers(
                    call.arguments
                        .iter()
                        .filter_map(|argument| argument.as_expression())
                        .flat_map(|argument| self.config_layers(argument, runner).0)
                        .collect(),
                );
            }
            _ => {}
        }
        Layers(literal_object(expression).into_iter().collect())
    }

    fn arrow_layers(
        &mut self,
        arrow: &'ast ArrowFunctionExpression<'ast>,
        runner: Runner,
    ) -> Layers<'ast> {
        if let Some(expression) = arrow.body.as_expression() {
            return self.config_layers(expression, runner);
        }
        let mut returned = Vec::new();
        if let oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) = &arrow.body {
            collect_returns(body, &mut returned);
        }
        self.layers_of_returns(returned, runner)
    }

    fn function_layers(&mut self, function: &'ast Function<'ast>, runner: Runner) -> Layers<'ast> {
        let mut returned = Vec::new();
        if let Some(body) = &function.body {
            collect_returns(body, &mut returned);
        }
        self.layers_of_returns(returned, runner)
    }

    /// Every object a configuration callback returns, in source order. A
    /// return that cannot be read, such as an imported value, is skipped like
    /// an unreadable argument; no branch setting a key means no finding.
    fn layers_of_returns(
        &mut self,
        returned: Vec<&'ast Expression<'ast>>,
        runner: Runner,
    ) -> Layers<'ast> {
        Layers(
            returned
                .into_iter()
                .flat_map(|expression| self.config_layers(expression, runner).0)
                .collect(),
        )
    }

    /// The projects of every layer, as Vitest's `mergeConfig` joins the lists.
    pub(super) fn projects(&mut self, config: &Layers<'ast>, runner: Runner) -> Vec<Layers<'ast>> {
        config
            .0
            .iter()
            .flat_map(|layer| self.layer_projects(layer, runner))
            .collect()
    }

    /// The projects of every layer, as Playwright's `defineConfig` joins the
    /// lists: a later project goes over an earlier one with the same name.
    pub(super) fn projects_by_name(
        &mut self,
        config: &Layers<'ast>,
        runner: Runner,
    ) -> Vec<Layers<'ast>> {
        let mut merged: Vec<Layers<'ast>> = Vec::new();
        for layer in &config.0 {
            let earlier = merged.len();
            for project in self.layer_projects(layer, runner) {
                let name = project.project_name();
                let same = merged[..earlier]
                    .iter_mut()
                    .find(|other| name.is_some() && other.project_name() == name);
                match same {
                    Some(other) => other.0.extend(project.0),
                    None => merged.push(project),
                }
            }
        }
        merged
    }

    fn layer_projects(
        &mut self,
        layer: &'ast ObjectExpression<'ast>,
        runner: Runner,
    ) -> Vec<Layers<'ast>> {
        let projects = property(layer, "projects").and_then(|property| property.value);
        let Some(Expression::ArrayExpression(array)) = projects.map(unwrap_ts_wrappers) else {
            return Vec::new();
        };
        array
            .elements
            .iter()
            .filter_map(|element| Some(self.config_layers(element.as_expression()?, runner)))
            .filter(|project| !project.is_empty())
            .collect()
    }
}
