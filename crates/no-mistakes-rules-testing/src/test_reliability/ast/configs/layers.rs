use super::super::{bindings::Runner, literal_object, property, Collector, ConfigProperty};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression};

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
        &self,
        expression: &'ast Expression<'ast>,
        runner: Runner,
    ) -> Layers<'ast> {
        let expression = self.resolve_const(expression);
        let Expression::CallExpression(call) = unwrap_ts_wrappers(expression) else {
            return Layers(literal_object(expression).into_iter().collect());
        };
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
        Layers(
            call.arguments
                .iter()
                .filter_map(|argument| argument.as_expression())
                .flat_map(|argument| self.config_layers(argument, runner).0)
                .collect(),
        )
    }

    /// The projects of every layer, as Vitest's `mergeConfig` joins the lists.
    pub(super) fn projects(&self, config: &Layers<'ast>, runner: Runner) -> Vec<Layers<'ast>> {
        config
            .0
            .iter()
            .flat_map(|layer| self.layer_projects(layer, runner))
            .collect()
    }

    /// The projects of every layer, as Playwright's `defineConfig` joins the
    /// lists: a later project goes over an earlier one with the same name.
    pub(super) fn projects_by_name(
        &self,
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
        &self,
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
