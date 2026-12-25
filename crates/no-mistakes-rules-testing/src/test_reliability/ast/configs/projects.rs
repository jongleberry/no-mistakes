use super::super::{bindings::Runner, Collector};
use super::combinations::Configs;
use super::layers::{Config, Layer};
use super::unread::Unread;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, Expression};

/// How many arrays one project list is read through. A constant that spreads
/// another one twice doubles the work at each step.
const MAX_ARRAYS: usize = 1000;

impl<'ast> Collector<'_, 'ast> {
    /// The projects of every layer, as Vitest's `mergeConfig` joins the lists.
    /// An unread layer that may add projects is only reported for its count.
    pub(super) fn projects(&self, config: &Config<'ast>, runner: Runner) -> Vec<Configs<'ast>> {
        let layers = config.parts("projects");
        layers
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
        for layer in config.parts("projects") {
            let earlier = merged.len();
            for project in self.layer_projects(config, &layer, runner) {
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
        let Some(property) = layer.property("projects") else {
            return Vec::new();
        };
        let mut list = ProjectList {
            reader: self,
            runner,
            arrays: 0,
            found: Vec::new(),
        };
        match property.value {
            Some(value) => list.value(value),
            None => {
                let unread = Unread::at(property.key_span);
                list.found.push(Configs::unread_part(unread));
            }
        }
        let found = list.found.into_iter();
        found.map(|project| project.within(config)).collect()
    }
}

struct ProjectList<'reader, 'scope, 'ast> {
    reader: &'reader Collector<'scope, 'ast>,
    runner: Runner,
    arrays: usize,
    found: Vec<Configs<'ast>>,
}

impl<'ast> ProjectList<'_, '_, 'ast> {
    fn value(&mut self, value: &'ast Expression<'ast>) {
        match unwrap_ts_wrappers(self.reader.resolve_const(value)) {
            Expression::ArrayExpression(array) if self.arrays < MAX_ARRAYS => {
                self.arrays += 1;
                for element in &array.elements {
                    self.element(element);
                }
            }
            Expression::ConditionalExpression(choice) => {
                for (branch, taken) in [(&choice.consequent, true), (&choice.alternate, false)] {
                    let before = self.found.len();
                    self.value(branch);
                    for project in &mut self.found[before..] {
                        let listed = project.clone().when(&choice.test, taken);
                        let absent = Configs::empty().when(&choice.test, !taken);
                        *project = Configs::either([listed, absent]);
                    }
                }
            }
            read if self.reader.sets_nothing(read) => {}
            _ => self.found.push(Configs::unread(value)),
        }
    }

    fn element(&mut self, element: &'ast ArrayExpressionElement<'ast>) {
        if let ArrayExpressionElement::SpreadElement(spread) = element {
            return self.value(&spread.argument);
        }
        let Some(value) = element.as_expression() else {
            return;
        };
        // A string names another config file, which is judged on its own.
        if !matches!(
            unwrap_ts_wrappers(self.reader.resolve_const(value)),
            Expression::StringLiteral(_) | Expression::TemplateLiteral(_)
        ) {
            self.found.push(self.reader.configs(value, self.runner));
        }
    }
}

/// The branches of one project that list it, grouped by the name they give it.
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
