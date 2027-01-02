use super::{CanonicalTarget, Link, ProducerTarget, Target};
use std::path::Path;

impl Link<'_> {
    pub(in super::super) fn uncertain_retry(&self, file: &Path, target: &Target) -> Option<String> {
        let CanonicalTarget::Uncertain(name) = self.canonical_target(file, target)? else {
            return None;
        };
        self.options
            .retries
            .iter()
            .any(|r| r.export == name)
            .then_some(name)
    }

    pub(in super::super) fn uncertain_producer(&self, file: &Path, target: &Target) -> bool {
        match self.canonical_target(file, target) {
            Some(CanonicalTarget::Uncertain(name)) => self
                .options
                .producers
                .iter()
                .any(|p| matches!(p,ProducerTarget::Module{export,..} if *export == name)),
            Some(CanonicalTarget::RepoExport { file, export, .. }) => self
                .file(&file)
                .and_then(|facts| facts.wrapped.get(&export))
                .is_some_and(|args| {
                    args.iter()
                        .any(|arg| self.match_producer(&file, arg).is_some())
                }),
            _ => false,
        }
    }
}
