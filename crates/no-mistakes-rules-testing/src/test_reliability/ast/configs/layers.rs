use super::super::{bindings::Runner, literal_object, property, Collector, ConfigProperty, Shape};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Expression, ObjectExpression, Statement,
};
use oxc_span::GetSpan;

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
            Expression::ArrowFunctionExpression(arrow) => {
                return self.callback_layers(arrow, runner);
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

    /// The object one configuration callback returns. A callback whose value
    /// cannot be determined, such as divergent returns, records an unverified
    /// retry count for Vitest rather than passing silently.
    fn callback_layers(
        &mut self,
        arrow: &'ast ArrowFunctionExpression<'ast>,
        runner: Runner,
    ) -> Layers<'ast> {
        let mut returned: Vec<&'ast Expression<'ast>> = Vec::new();
        if let Some(expression) = arrow.body.as_expression() {
            returned.push(expression);
        } else if let ArrowFunctionBody::FunctionBody(body) = &arrow.body {
            collect_returns(&body.statements, &mut returned);
        }
        let mut objects: Vec<&'ast ObjectExpression<'ast>> = Vec::new();
        for expression in &returned {
            let expression = self.resolve_const(expression);
            if let Some(object) = literal_object(expression) {
                if !objects.iter().any(|other| std::ptr::eq(*other, object)) {
                    objects.push(object);
                }
            }
        }
        if objects.len() == 1 && returned.len() == 1 {
            return Layers(objects);
        }
        if matches!(runner, Runner::Vitest) {
            self.record(
                Shape::Retry("Vitest test.retry", None),
                arrow.body.span(),
                None,
            );
        }
        Layers::default()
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

/// Every `return` value of a configuration callback, through the control flow
/// an ordinary config uses. Nested functions are not entered: their returns
/// belong to them.
fn collect_returns<'ast>(
    statements: &'ast [Statement<'ast>],
    returned: &mut Vec<&'ast Expression<'ast>>,
) {
    for statement in statements {
        match statement {
            Statement::ReturnStatement(statement) => {
                if let Some(argument) = &statement.argument {
                    returned.push(argument);
                }
            }
            Statement::BlockStatement(block) => collect_returns(&block.body, returned),
            Statement::IfStatement(branch) => {
                collect_returns(std::slice::from_ref(&branch.consequent), returned);
                if let Some(alternate) = &branch.alternate {
                    collect_returns(std::slice::from_ref(alternate), returned);
                }
            }
            Statement::DoWhileStatement(body) => {
                collect_returns(std::slice::from_ref(&body.body), returned);
            }
            Statement::WhileStatement(body) => {
                collect_returns(std::slice::from_ref(&body.body), returned);
            }
            Statement::ForStatement(body) => {
                collect_returns(std::slice::from_ref(&body.body), returned);
            }
            Statement::ForInStatement(body) => {
                collect_returns(std::slice::from_ref(&body.body), returned);
            }
            Statement::ForOfStatement(body) => {
                collect_returns(std::slice::from_ref(&body.body), returned);
            }
            Statement::LabeledStatement(labeled) => {
                collect_returns(std::slice::from_ref(&labeled.body), returned);
            }
            Statement::TryStatement(attempt) => {
                collect_returns(&attempt.block.body, returned);
                if let Some(handler) = &attempt.handler {
                    collect_returns(&handler.body.body, returned);
                }
                if let Some(finalizer) = &attempt.finalizer {
                    collect_returns(&finalizer.body, returned);
                }
            }
            Statement::SwitchStatement(switch) => {
                for case in &switch.cases {
                    collect_returns(&case.consequent, returned);
                }
            }
            _ => {}
        }
    }
}
