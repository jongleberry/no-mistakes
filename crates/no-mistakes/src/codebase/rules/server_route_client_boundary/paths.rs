use super::super::path_filter::RulePathFilter;
use crate::codebase::config::InferredRoots;
use crate::config::v2::schema::{NoMistakesConfig, ProjectType, RuleDef};
use globset::{Glob, GlobBuilder, GlobSet, GlobSetBuilder};
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

pub(super) fn route_globset_for_rule(config: &NoMistakesConfig, rule: &RuleDef) -> Option<GlobSet> {
    let mut globs = Vec::new();
    for (project_name, project) in &config.projects {
        if !rule.applies_to_repository()
            && !rule.projects.iter().any(|target| target == project_name)
        {
            continue;
        }
        if project.routes.is_empty()
            || project
                .type_
                .as_ref()
                .is_some_and(|type_| type_ != &ProjectType::Server)
        {
            continue;
        }
        let root = project.root.as_deref().unwrap_or(".");
        for route in &project.routes {
            globs.push(project_relative_glob(root, route));
        }
    }
    compile_globs(&globs)
}

pub(super) fn relative_path<'a>(root: &'a Path, path: &'a Path) -> &'a Path {
    path.strip_prefix(root).unwrap_or(path)
}

pub(super) struct ExcludeMatcher {
    globset: Option<GlobSet>,
    literal_components: HashSet<String>,
    literal_paths: Vec<PathBuf>,
}

impl ExcludeMatcher {
    pub(super) fn new(excludes: &[String]) -> Self {
        let mut builder = GlobSetBuilder::new();
        let mut has_globs = false;
        let mut literal_components = HashSet::new();
        let mut literal_paths = Vec::new();
        for exclude in excludes {
            let exclude = normalize_exclude(exclude);
            match compile_exclude_glob(exclude) {
                Ok(Some(glob)) => {
                    builder.add(glob);
                    has_globs = true;
                }
                Ok(None) if exclude.contains('/') => literal_paths.push(PathBuf::from(exclude)),
                Ok(None) => {
                    literal_components.insert(exclude.to_owned());
                }
                Err(_) => {}
            }
        }
        let globset = has_globs.then(|| builder.build().ok()).flatten();
        Self {
            globset,
            literal_components,
            literal_paths,
        }
    }

    pub(super) fn is_match(&self, root: &Path, path: &Path) -> bool {
        let rel = relative_path(root, path);
        self.globset.as_ref().is_some_and(|set| set.is_match(rel))
            || self
                .literal_paths
                .iter()
                .any(|literal| rel == literal || rel.starts_with(literal))
            || rel.components().any(|component| match component {
                Component::Normal(name) => name
                    .to_str()
                    .is_some_and(|name| self.literal_components.contains(name)),
                _ => false,
            })
    }
}

fn project_relative_glob(root: &str, route: &str) -> String {
    let root = root.trim().trim_matches('/').trim_start_matches("./");
    let route = route
        .trim()
        .trim_start_matches('/')
        .trim_start_matches("./");
    if root.is_empty() || root == "." || route.starts_with(&format!("{root}/")) {
        route.to_string()
    } else {
        format!("{root}/{route}")
    }
}

pub(in crate::codebase::rules) fn normalize_exclude(exclude: &str) -> &str {
    exclude
        .trim()
        .trim_start_matches('/')
        .trim_start_matches("./")
}

fn compile_globs(globs: &[String]) -> Option<GlobSet> {
    if globs.is_empty() {
        return None;
    }
    let mut builder = GlobSetBuilder::new();
    let mut added = 0usize;
    for pattern in globs {
        if let Ok(glob) = GlobBuilder::new(pattern).literal_separator(false).build() {
            builder.add(glob);
            added += 1;
        }
    }
    (added > 0).then(|| builder.build().ok()).flatten()
}

pub(in crate::codebase::rules) fn compile_exclude_glob(
    pattern: &str,
) -> Result<Option<Glob>, globset::Error> {
    has_glob_meta(pattern)
        .then(|| GlobBuilder::new(pattern).literal_separator(false).build())
        .transpose()
}

fn has_glob_meta(pattern: &str) -> bool {
    pattern
        .chars()
        .any(|char| matches!(char, '*' | '?' | '[' | '{'))
}

pub(super) struct RouteScope<'a> {
    root: &'a Path,
    routes: GlobSet,
    filter: RulePathFilter,
    excludes: ExcludeMatcher,
}

impl<'a> RouteScope<'a> {
    pub(super) fn new(
        root: &'a Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        inferred: &mut InferredRoots,
    ) -> anyhow::Result<Option<Self>> {
        let options: super::Options = rule.try_rule_options()?;
        let filter = RulePathFilter::new_with_inferred(root, config, rule, inferred)?;
        Ok(route_globset_for_rule(config, rule).map(|routes| Self {
            root,
            routes,
            filter,
            excludes: ExcludeMatcher::new(&options.excludes),
        }))
    }

    pub(super) fn allows(&self, path: &Path) -> bool {
        !self.excludes.is_match(self.root, path) && self.filter.is_match(path)
    }

    pub(super) fn is_route(&self, path: &Path) -> bool {
        self.matches_glob(path) && self.allows(path)
    }

    pub(super) fn matches_glob(&self, path: &Path) -> bool {
        self.routes.is_match(relative_path(self.root, path))
    }
}

pub(crate) fn uses_csharp_projects(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> bool {
    let mut inferred = InferredRoots::default();
    config
        .rule_applications(super::RULE_ID)
        .into_iter()
        .any(|rule| {
            let Ok(Some(scope)) = RouteScope::new(root, config, rule, &mut inferred) else {
                return false;
            };
            files
                .iter()
                .any(|path| path.extension().is_some_and(|ext| ext == "cs") && scope.is_route(path))
        })
}
