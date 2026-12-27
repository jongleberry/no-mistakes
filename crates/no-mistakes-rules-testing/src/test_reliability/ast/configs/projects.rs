use super::super::{bindings::Runner, Collector};
use super::combinations::Configs;
use super::layers::{Config, Layer, Source};
use super::project_list::ProjectList;
use super::unread::Unread;
use crate::test_reliability::Position;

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
        let mut merged = Vec::new();
        let mut layers = config.parts("projects").into_iter().peekable();
        while let Some(layer) = layers.next() {
            let mut projects = self.layer_projects(config, &layer, runner);
            if layers.peek().is_some() {
                defer_overridable_imports(&mut projects);
            }
            merge_layer_projects(&mut merged, projects, layer.certain);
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
        let found = match property.value {
            Some(value) => ProjectList::read(self, value, runner),
            None => {
                let method = Configs::unread_part(Unread::at(property.key_span));
                vec![method.standing(Position::Projects)]
            }
        };
        let found = found.into_iter();
        found.map(|project| project.within(config)).collect()
    }
}

/// A later Playwright layer can replace retries by project name. An import
/// has no name yet, so its isolated findings cannot decide the merged count.
fn defer_overridable_imports(projects: &mut [Configs<'_>]) {
    for config in projects.iter_mut().flat_map(|project| &mut project.0) {
        for layer in &mut config.layers {
            if let Source::Unread(unread) = &mut layer.source {
                if matches!(unread.position, Position::Project | Position::Projects) {
                    *unread = Unread::at(unread.span);
                }
            }
        }
    }
}

pub(super) fn merge_projects_by_name(
    projects: Vec<Configs<'_>>,
) -> Vec<(Option<String>, Configs<'_>)> {
    let mut merged = Vec::new();
    merge_layer_projects(&mut merged, projects, true);
    merged
}

fn merge_layer_projects<'ast>(
    merged: &mut Vec<(Option<String>, Configs<'ast>)>,
    projects: Vec<Configs<'ast>>,
    certain: bool,
) {
    let earlier = merged.len();
    for project in projects {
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
                !certain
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
