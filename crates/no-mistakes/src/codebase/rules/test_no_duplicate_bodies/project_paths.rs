use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const PREFIX: &str = "@project/";

#[derive(Default)]
pub(crate) struct ProjectPaths(Vec<Project>);

struct Project {
    name: String,
    id: String,
    root: PathBuf,
}

pub(crate) struct ExternalPath<'a> {
    project: &'a Project,
    relative: &'a Path,
}

impl ProjectPaths {
    pub(crate) fn new(root: &Path, config: &NoMistakesConfig) -> Self {
        let names: BTreeSet<_> = config
            .rule_applications(super::RULE_ID)
            .into_iter()
            .flat_map(|rule| &rule.projects)
            .collect();
        let mut projects = names
            .into_iter()
            .filter_map(|name| {
                let configured = config.projects.get(name)?.root.as_deref()?;
                let path = normalize_path(&crate::config::resolve(root, Path::new(configured)));
                (!path.starts_with(root)).then(|| Project {
                    name: name.clone(),
                    id: crate::check_ratchet::fingerprint([name.as_str()]),
                    root: path,
                })
            })
            .collect::<Vec<_>>();
        projects.sort_by_key(|project| std::cmp::Reverse(project.root.components().count()));
        Self(projects)
    }

    pub(crate) fn advisory<'a>(&'a self, rule: &str, file: &'a str) -> Option<ExternalPath<'a>> {
        (rule == super::RULE_ID)
            .then(|| self.external(Path::new(file)))
            .flatten()
    }

    pub(crate) fn external<'a>(&'a self, path: &'a Path) -> Option<ExternalPath<'a>> {
        self.0.iter().find_map(|project| {
            let relative = path.strip_prefix(&project.root).ok()?;
            Some(ExternalPath { project, relative })
        })
    }

    pub(crate) fn resolve(&self, root: &Path, kind: &str, key: &str) -> Option<PathBuf> {
        let Some(external) = key
            .strip_prefix(PREFIX)
            .filter(|_| kind.strip_prefix("advisory:") == Some(super::RULE_ID))
        else {
            return Some(RepoPath::resolve_native_path(root, Path::new(key)));
        };
        let (id, relative) = external.split_once('/')?;
        let project = self.0.iter().find(|project| project.id == id)?;
        Some(RepoPath::parse(relative).ok()?.to_os_path(&project.root))
    }
}

impl ExternalPath<'_> {
    pub(crate) fn key(&self) -> String {
        let path = relative_slash_path(Path::new(""), self.relative);
        format!("{PREFIX}{}/{path}", self.project.id)
    }

    pub(crate) fn display(&self) -> String {
        let path = relative_slash_path(Path::new(""), self.relative);
        format!("{PREFIX}{}/{path}", self.project.name)
    }

    pub(crate) fn root(&self) -> &Path {
        &self.project.root
    }
}
