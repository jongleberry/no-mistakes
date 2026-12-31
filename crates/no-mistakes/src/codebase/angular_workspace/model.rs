use serde_json::Value;
use std::path::PathBuf;

/// What an Angular build executor does with the entries `dead-exports` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BuilderKind {
    pub(crate) server_option: bool,
    pub(crate) server_main: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TargetKind {
    /// A build-like executor: it can declare `fileReplacements`.
    Build(BuilderKind),
    /// `@angular/build:unit-test`, which runs Vitest on a selected build.
    UnitTest,
}

/// One workspace target with its option layers kept apart, so the effective
/// options of a configuration can be rebuilt in Architect's order.
#[derive(Clone, Debug)]
pub(crate) struct AngularTarget {
    pub(crate) name: String,
    pub(crate) kind: TargetKind,
    pub(crate) options: Option<Value>,
    pub(crate) configurations: Vec<(String, Value)>,
    pub(crate) default_configuration: Option<String>,
}

impl AngularTarget {
    pub(crate) fn configuration(&self, name: &str) -> Option<&Value> {
        self.configurations
            .iter()
            .find(|(configuration, _)| configuration == name)
            .map(|(_, value)| value)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct AngularProject {
    pub(crate) name: String,
    /// Directory that relative option paths resolve against.
    pub(crate) base_dir: PathBuf,
    /// Normalized project directory.
    pub(crate) root: PathBuf,
    pub(crate) targets: Vec<AngularTarget>,
}

impl AngularProject {
    pub(crate) fn target(&self, name: &str) -> Option<&AngularTarget> {
        self.targets.iter().find(|target| target.name == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnreadableKind {
    Read,
    Parse,
}

#[derive(Clone, Debug)]
pub(crate) struct UnreadableManifest {
    pub(crate) manifest: PathBuf,
    pub(crate) kind: UnreadableKind,
    pub(crate) message: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct AngularWorkspace {
    pub(crate) projects: Vec<AngularProject>,
    pub(crate) unreadable: Vec<UnreadableManifest>,
}

impl AngularWorkspace {
    pub(crate) fn project(&self, name: &str) -> Option<&AngularProject> {
        self.projects.iter().find(|project| project.name == name)
    }
}
