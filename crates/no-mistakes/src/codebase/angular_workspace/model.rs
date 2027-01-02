use serde_json::Value;
use std::path::{Path, PathBuf};

/// What an Angular build executor does with the entries `dead-exports` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuilderKind {
    pub server_option: bool,
    pub server_main: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetKind {
    /// A build-like executor: it can declare `fileReplacements`.
    Build(BuilderKind),
    /// `@angular/build:unit-test`, which runs Vitest on a selected build.
    UnitTest,
}

/// One workspace target with its option layers kept apart, so the effective
/// options of a configuration can be rebuilt in Architect's order.
#[derive(Clone, Debug)]
pub struct AngularTarget {
    pub name: String,
    pub kind: TargetKind,
    pub options: Option<Value>,
    pub configurations: Vec<(String, Value)>,
    pub default_configuration: Option<String>,
}

impl AngularTarget {
    pub fn configuration(&self, name: &str) -> Option<&Value> {
        self.configurations
            .iter()
            .find(|(configuration, _)| configuration == name)
            .map(|(_, value)| value)
    }
}

#[derive(Clone, Debug)]
pub struct AngularProject {
    pub name: String,
    /// Normalized workspace directory that relative option paths resolve against.
    pub base_dir: PathBuf,
    /// Normalized project directory.
    pub root: PathBuf,
    pub targets: Vec<AngularTarget>,
}

impl AngularProject {
    pub fn target(&self, name: &str) -> Option<&AngularTarget> {
        self.targets.iter().find(|target| target.name == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnreadableKind {
    Read,
    Parse,
}

#[derive(Clone, Debug)]
pub struct UnreadableManifest {
    pub manifest: PathBuf,
    pub kind: UnreadableKind,
    pub message: String,
}

#[derive(Clone, Debug, Default)]
pub struct AngularWorkspace {
    pub projects: Vec<AngularProject>,
    pub unreadable: Vec<UnreadableManifest>,
}

impl AngularWorkspace {
    pub fn project(&self, workspace: &Path, name: &str) -> Option<&AngularProject> {
        self.projects
            .iter()
            .find(|project| project.base_dir == workspace && project.name == name)
    }
}
