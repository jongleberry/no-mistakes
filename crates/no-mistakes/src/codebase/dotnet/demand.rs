use super::{DotnetFactMap, DotnetFileFacts};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
#[doc(hidden)]
pub enum InvocationDemand<'a> {
    None,
    All,
    ExtensionsOf(&'a Path),
}

impl From<bool> for InvocationDemand<'_> {
    fn from(value: bool) -> Self {
        if value {
            Self::All
        } else {
            Self::None
        }
    }
}

impl<'a> InvocationDemand<'a> {
    pub(super) fn required(self, has_extension: bool) -> bool {
        match self {
            Self::All => true,
            Self::None => false,
            Self::ExtensionsOf(_) => has_extension,
        }
    }

    pub(crate) fn satisfied_by(self, facts: &DotnetFactMap) -> bool {
        facts.invocations_collected
            || match self {
                Self::All => false,
                Self::None => true,
                Self::ExtensionsOf(path) => {
                    !facts.files.get(path).is_some_and(|file| file.has_extension)
                }
            }
    }

    pub(super) fn parse_files(
        self,
        files: &[PathBuf],
        facts: &mut DotnetFactMap,
        parse: impl Fn(&Path, InvocationDemand<'a>) -> Option<DotnetFileFacts> + Sync,
    ) -> Vec<(PathBuf, Option<DotnetFileFacts>)> {
        // Keep the target's extraction, including an unread result. Only the
        // remaining files can run in parallel after extension demand is known.
        let target = match self {
            Self::ExtensionsOf(path) => files.iter().find(|p| p.as_path() == path),
            _ => None,
        };
        let first = target.map(|path| (path.clone(), parse(path, self)));
        let calls = self.required(
            first
                .as_ref()
                .and_then(|(_, file)| file.as_ref())
                .is_some_and(|file| file.has_extension),
        );
        facts.invocations_collected = calls;
        let observer = crate::diagnostics::current();
        let parse_file = |path: &PathBuf| (path.clone(), parse(path, calls.into()));
        let mut parsed: Vec<_> = if let Some(observer) = observer {
            files
                .par_iter()
                .filter(|path| Some(*path) != target)
                .map(|path| {
                    crate::diagnostics::with_observer(Some(observer.clone()), || {
                        crate::diagnostics::with_timing_kind(
                            crate::diagnostics::TimingKind::Parallel,
                            || parse_file(path),
                        )
                    })
                })
                .collect()
        } else {
            files
                .par_iter()
                .filter(|path| Some(*path) != target)
                .map(parse_file)
                .collect()
        };
        parsed.extend(first);
        parsed
    }
}
