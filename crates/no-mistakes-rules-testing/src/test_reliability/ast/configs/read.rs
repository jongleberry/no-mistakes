use super::super::{bindings::Runner, property, Collector};
use super::layers::{Config, Configs, Layer};
use super::returns::collect_returns;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, FunctionBody};

impl<'ast> Collector<'_, 'ast> {
    /// Every configuration that `expression` can evaluate to.
    pub(super) fn configs(
        &self,
        expression: &'ast Expression<'ast>,
        runner: Runner,
    ) -> Configs<'ast> {
        let resolved = self.resolve_const(expression);
        if std::ptr::eq(resolved, expression) {
            return self.read_configs(expression, runner);
        }
        let key = (
            std::ptr::from_ref(resolved).addr(),
            runner == Runner::Vitest,
        );
        if let Some(known) = self.read_constants.0.borrow().get(&key) {
            return known.clone();
        }
        let configs = self.read_configs(resolved, runner);
        self.read_constants
            .0
            .borrow_mut()
            .insert(key, configs.clone());
        configs
    }

    fn read_configs(&self, expression: &'ast Expression<'ast>, runner: Runner) -> Configs<'ast> {
        match unwrap_ts_wrappers(expression) {
            Expression::ObjectExpression(object) => Configs::object(object),
            Expression::ConditionalExpression(choice) => Configs::either([
                self.configs(&choice.consequent, runner)
                    .when(&choice.test, true),
                self.configs(&choice.alternate, runner)
                    .when(&choice.test, false),
            ]),
            // Only Vite and Vitest call an exported function.
            Expression::ArrowFunctionExpression(arrow) if runner == Runner::Vitest => {
                match arrow.get_expression() {
                    Some(value) => self.configs(value, runner),
                    None => self.returned_configs(arrow.get_function_body(), runner),
                }
            }
            Expression::FunctionExpression(function) if runner == Runner::Vitest => {
                self.returned_configs(function.body.as_deref(), runner)
            }
            Expression::CallExpression(call) if self.merges_configs(call, runner) => {
                let arguments = call.arguments.iter();
                let arguments = arguments.filter_map(|argument| argument.as_expression());
                Configs::merged(
                    arguments
                        .map(|argument| self.configs(argument, runner))
                        .collect(),
                )
            }
            _ => Configs::unread(),
        }
    }

    /// The configurations of every `return` of a configuration callback.
    pub(super) fn returned_configs(
        &self,
        body: Option<&'ast FunctionBody<'ast>>,
        runner: Runner,
    ) -> Configs<'ast> {
        let returned = body.map(collect_returns).unwrap_or_default();
        Configs::either(returned.into_iter().map(|returned| {
            let path = returned.path.into_iter();
            path.fold(
                self.configs(returned.value, runner),
                |configs, (test, taken)| configs.when(test, taken),
            )
        }))
    }

    fn merges_configs(&self, call: &CallExpression<'ast>, runner: Runner) -> bool {
        self.bindings
            .call(&call.callee)
            .is_some_and(|(owner, members)| {
                owner == runner
                    && matches!(
                        members.as_slice(),
                        ["defineConfig" | "defineProject" | "mergeConfig"]
                    )
            })
    }

    /// The projects of every layer, as Vitest's `mergeConfig` joins the lists.
    pub(super) fn projects(&self, config: &Config<'ast>, runner: Runner) -> Vec<Configs<'ast>> {
        config
            .layers
            .iter()
            .flat_map(|layer| self.layer_projects(config, layer, runner))
            .collect()
    }

    /// The projects of every layer, as Playwright's `defineConfig` joins the
    /// lists: a later project goes over an earlier one with the same name.
    pub(super) fn projects_by_name(
        &self,
        config: &Config<'ast>,
        runner: Runner,
    ) -> Vec<(Option<String>, Configs<'ast>)> {
        let mut merged: Vec<(Option<String>, Configs<'ast>)> = Vec::new();
        for layer in &config.layers {
            let earlier = merged.len();
            for project in self.layer_projects(config, layer, runner) {
                for (name, named) in by_name(&project) {
                    let same = merged[..earlier]
                        .iter_mut()
                        .find(|(other, _)| name.is_some() && *other == name);
                    let Some((_, known)) = same else {
                        merged.push((name, named));
                        continue;
                    };
                    // A branch that does not list the project leaves the earlier one as it is.
                    let mut unchanged = known.clone();
                    unchanged.0.retain(|earlier| {
                        let mut branches = project.0.iter();
                        !layer.certain
                            || branches.any(|branch| {
                                (branch.layers.is_empty() || branch.project_name() != name)
                                    && earlier.choices.allow(&branch.choices)
                            })
                    });
                    // A branch that excludes every earlier one sets the project alone.
                    let mut alone = named.clone();
                    alone.0.retain(|later| {
                        let mut earlier = known.0.iter();
                        !earlier.any(|earlier| earlier.choices.allow(&later.choices))
                    });
                    let joined = Configs::merged(vec![known.clone(), named]);
                    *known = Configs::either([unchanged, joined, alone]);
                }
            }
        }
        merged
    }

    /// The projects of one layer, as far as the choices of `config` allow them.
    fn layer_projects(
        &self,
        config: &Config<'ast>,
        layer: &Layer<'ast>,
        runner: Runner,
    ) -> Vec<Configs<'ast>> {
        let projects = property(layer.object, "projects").and_then(|property| property.value);
        let Some(Expression::ArrayExpression(array)) = projects.map(unwrap_ts_wrappers) else {
            return Vec::new();
        };
        let elements = array.elements.iter();
        elements
            .filter_map(|element| Some(self.configs(element.as_expression()?, runner)))
            .map(|project| project.within(config))
            .collect()
    }
}

/// The readable branches of one project, grouped by the name they give it.
fn by_name<'ast>(project: &Configs<'ast>) -> Vec<(Option<String>, Configs<'ast>)> {
    let mut groups: Vec<(Option<String>, Configs<'ast>)> = Vec::new();
    for config in &project.0 {
        if config.layers.is_empty() {
            continue;
        }
        let name = config.project_name();
        match groups.iter_mut().find(|(other, _)| *other == name) {
            Some((_, group)) => group.0.push(config.clone()),
            None => groups.push((name, Configs(vec![config.clone()]))),
        }
    }
    groups
}
