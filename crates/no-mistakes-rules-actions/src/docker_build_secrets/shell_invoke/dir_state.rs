use super::super::shell_walk::constants::ResolvedDir;
use crate::workflow_script_paths::scripts::resolve_rel_path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in super::super) enum DirState {
    Relative(String),
    RepoRoot(String),
    Unknown,
}

impl DirState {
    pub(in super::super) fn root() -> Self {
        Self::Relative(String::new())
    }

    pub(in super::super) fn join(self, other: Self) -> Self {
        if self == other {
            self
        } else {
            Self::Unknown
        }
    }

    pub(in super::super) fn step(self, dir: &str) -> Self {
        if dir.is_empty()
            || dir == "-"
            || dir.starts_with('/')
            || dir.starts_with('~')
            || dir.contains('$')
        {
            return Self::Unknown;
        }
        match self {
            Self::Relative(base) => {
                resolve_rel_path(&base, dir).map_or(Self::Unknown, Self::Relative)
            }
            Self::RepoRoot(base) => {
                resolve_rel_path(&base, dir).map_or(Self::Unknown, Self::RepoRoot)
            }
            Self::Unknown => Self::Unknown,
        }
    }

    pub(in super::super) fn step_resolved(self, resolved: &ResolvedDir) -> Self {
        match resolved {
            ResolvedDir::Relative(path) => self.step(path),
            ResolvedDir::RepoRoot(path) => Self::RepoRoot(path.clone()),
        }
    }
}
