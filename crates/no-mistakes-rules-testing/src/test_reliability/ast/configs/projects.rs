use super::super::{bindings::Runner, Collector};
use super::choices::Choices;
use super::combinations::Configs;
use super::layers::{Config, Layer, Source};
use super::project_list::ProjectList;
use super::unread::Unread;
use crate::test_reliability::Position;

impl<'ast> Collector<'_, 'ast> {
    /// The projects of every layer, as Vitest's `mergeConfig` joins the lists.
    /// An unread layer that may add projects is only reported for its count.
    pub(super) fn projects(&self, config: &Config<'ast>, runner: Runner) -> Vec<Configs<'ast>> {
        self.config_parts(config, "projects")
            .into_iter()
            .flat_map(|part| self.layer_projects(&part.survival, &part.layer, runner))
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
        let mut parts = self.config_parts(config, "projects").into_iter().peekable();
        while let Some(part) = parts.next() {
            let mut projects = self.layer_projects(&part.survival, &part.layer, runner);
            if parts.peek().is_some() {
                defer_overridable_imports(&mut projects);
            }
            self.merge_layer_projects(
                &mut merged,
                projects,
                part.layer.certain && part.guards.is_empty(),
            );
        }
        merged
    }

    /// The projects of one layer, as far as `survival` choices allow them.
    fn layer_projects(
        &self,
        survival: &Choices<'ast>,
        layer: &Layer<'ast>,
        runner: Runner,
    ) -> Vec<Configs<'ast>> {
        let Some(property) = self.layer_property(layer, "projects") else {
            return Vec::new();
        };
        let found = match property.value {
            Some(value) => ProjectList::read(self, value, runner),
            None => {
                let method = Configs::unread_part(Unread::at(property.key_span));
                vec![method.standing(Position::Projects)]
            }
        };
        found
            .into_iter()
            .map(|project| self.within_choices(project, survival))
            .collect()
    }

    pub(super) fn merge_projects_by_name(
        &self,
        projects: Vec<Configs<'ast>>,
    ) -> Vec<(Option<String>, Configs<'ast>)> {
        let mut merged = Vec::new();
        self.merge_layer_projects(&mut merged, projects, true);
        merged
    }

    fn merge_layer_projects(
        &self,
        merged: &mut Vec<(Option<String>, Configs<'ast>)>,
        projects: Vec<Configs<'ast>>,
        certain: bool,
    ) {
        let earlier = merged.len();
        for project in projects {
            for (name, named) in self.by_name(&project) {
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
                            (branch.layers.is_empty() || branch.project_name(self) != name)
                                && self.choices_compatible(&earlier.choices, &branch.choices)
                        })
                });
                // A branch that excludes every earlier one sets the project alone.
                let mut alone = named.clone();
                alone.0.retain(|later| {
                    let mut earlier = known.0.iter();
                    !earlier
                        .any(|earlier| self.choices_compatible(&earlier.choices, &later.choices))
                });
                let joined = self.merged_configs(vec![known.clone(), named]);
                *known = Configs::either([unchanged, joined, alone]);
            }
        }
    }

    /// The branches of one project that list it, grouped by the name they give it.
    fn by_name(&self, project: &Configs<'ast>) -> Vec<(Option<String>, Configs<'ast>)> {
        let mut groups: Vec<(Option<String>, Configs<'ast>)> = Vec::new();
        for config in &project.0 {
            if config.layers.is_empty() {
                continue;
            }
            let name = config.project_name(self);
            match groups.iter_mut().find(|(other, _)| *other == name) {
                Some((_, group)) => group.0.push(config.clone()),
                None => groups.push((name, Configs(vec![config.clone()]))),
            }
        }
        groups
    }
}

/// Keep the import intact. Only after resolution can the rule tell whether
/// a same-name override could change the verdict at the configured limit.
fn defer_overridable_imports(projects: &mut [Configs<'_>]) {
    for config in projects.iter_mut().flat_map(|project| &mut project.0) {
        for layer in &mut config.layers {
            if let Source::Unread(unread) = &mut layer.source {
                if matches!(unread.position, Position::Project | Position::Projects) {
                    unread.may_be_overridden = true;
                }
            }
        }
    }
}
