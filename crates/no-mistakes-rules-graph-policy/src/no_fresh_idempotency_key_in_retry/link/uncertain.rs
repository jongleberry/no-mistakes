use super::{CanonicalTarget, Link, ProducerTarget, Target};
use std::path::Path;

impl Link<'_> {
    pub(in super::super) fn uncertain_retry(&self, file: &Path, target: &Target) -> Option<String> {
        match self.canonical_target(file, target)? {
            CanonicalTarget::Uncertain(name) => self
                .options
                .retries
                .iter()
                .any(|r| r.export == name)
                .then_some(name),
            CanonicalTarget::RepoExport {
                file,
                export,
                member_path,
            } if member_path.is_empty() => self
                .file(&file)?
                .wrapped
                .get(&export)?
                .iter()
                .any(|arg| self.match_retry(&file, arg).is_some())
                .then_some(export),
            _ => None,
        }
    }

    pub(in super::super) fn uncertain_producer(&self, file: &Path, target: &Target) -> bool {
        if let Target::Local(symbol) = target {
            return self
                .file(file)
                .is_some_and(|facts| facts.call_results.contains(symbol));
        }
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
