use crate::codebase::rules::path_filter::RulePathFilter;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const PREFIX: &str = "@project/";

#[derive(Default)]
pub(crate) struct ProjectPaths(Vec<Project>);

struct Project {
    name: String,
    id: String,
    root: PathBuf,
    applications: Vec<RulePathFilter>,
}

pub(crate) struct ExternalPath<'a> {
    project: &'a Project,
    relative: &'a Path,
}

impl ProjectPaths {
    pub(crate) fn new(root: &Path, config: &NoMistakesConfig) -> Self {
        Self::for_applications(root, config, config.rule_applications(super::RULE_ID))
    }

    pub(super) fn for_applications<'a>(
        root: &Path,
        config: &NoMistakesConfig,
        applications: impl IntoIterator<Item = &'a RuleDef>,
    ) -> Self {
        let mut projects = BTreeMap::new();
        for rule in applications {
            for name in &rule.projects {
                let Some(configured) = config.projects.get(name).and_then(|p| p.root.as_deref())
                else {
                    continue;
                };
                let path = normalize_path(&crate::config::resolve(root, Path::new(configured)));
                if path.starts_with(root) {
                    continue;
                }
                let mut application = rule.clone();
                application.projects.retain(|project| project == name);
                // The producer reports invalid filters through its normal selection path.
                let Ok(filter) = RulePathFilter::new(root, config, &application) else {
                    continue;
                };
                projects
                    .entry(name)
                    .or_insert_with(|| Project {
                        name: name.clone(),
                        id: crate::check_ratchet::fingerprint([name.as_str()]),
                        root: path,
                        applications: Vec::new(),
                    })
                    .applications
                    .push(filter);
            }
        }
        let mut projects: Vec<_> = projects.into_values().collect();
        projects.sort_by_key(|project| std::cmp::Reverse(project.root.components().count()));
        Self(projects)
    }

    pub(super) fn external<'a>(&'a self, path: &'a Path) -> Option<ExternalPath<'a>> {
        self.0.iter().find_map(|project| {
            let relative = path.strip_prefix(&project.root).ok()?;
            project
                .includes(path)
                .then_some(ExternalPath { project, relative })
        })
    }

    pub(crate) fn external_displayed<'a>(&'a self, file: &'a str) -> Option<ExternalPath<'a>> {
        self.0.iter().find_map(|project| {
            let display_root = RepoPath::slash_os_display(&project.root);
            let relative = Path::new(file)
                .strip_prefix(Path::new(&display_root))
                .ok()?;
            project
                .includes(&project.root.join(relative))
                .then_some(ExternalPath { project, relative })
        })
    }

    pub(crate) fn resolve(&self, root: &Path, kind: &str, key: &str) -> Option<PathBuf> {
        let Some((id, relative)) = external_project_key_parts(key).filter(|_| {
            matches!(
                kind.strip_prefix("advisory:"),
                Some(super::RULE_ID | "invalid-disable-directive" | "unused-disable-directive")
            )
        }) else {
            return Some(RepoPath::resolve_native_path(root, Path::new(key)));
        };
        let project = self.0.iter().find(|project| project.id == id)?;
        let path = RepoPath::parse(relative).ok()?.to_os_path(&project.root);
        project.includes(&path).then_some(path)
    }
}

pub fn is_external_project_key(key: &str) -> bool {
    external_project_key_parts(key).is_some()
}

fn external_project_key_parts(key: &str) -> Option<(&str, &str)> {
    let (id, relative) = key.strip_prefix(PREFIX)?.split_once('/')?;
    is_project_id(id).then_some((id, relative))
}

fn is_project_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

impl Project {
    fn includes(&self, path: &Path) -> bool {
        self.applications.iter().any(|filter| filter.is_match(path))
    }
}

impl ExternalPath<'_> {
    pub(crate) fn key(&self) -> String {
        let path = self.relative();
        format!("{PREFIX}{}/{path}", self.project.id)
    }

    pub(crate) fn display(&self) -> String {
        let path = self.relative();
        format!("{PREFIX}{}/{path}", self.project.name)
    }

    pub(crate) fn root(&self) -> &Path {
        &self.project.root
    }

    pub(crate) fn native_path(&self) -> PathBuf {
        self.project.root.join(self.relative)
    }

    pub(crate) fn relative(&self) -> String {
        relative_slash_path(Path::new(""), self.relative)
    }
}
