use super::super::dotnet_owners::Owners;
use super::super::native_fallback_lang::owning_root;
use super::{native_fallback_tests, NativeFallbackScope, Path, PathBuf, TestFramework};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// What decides the fallback tests of a changed file.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Module {
    /// The configured package, module or app that owns the file, if any.
    Configured(Option<String>),
    /// .NET projects and Swift manifests have tests of their own.
    File(PathBuf),
}

/// The fallback tests of each module, computed once per plan.
pub(super) struct ModuleTests<'a, 'o> {
    scope: NativeFallbackScope<'a>,
    owners: &'o mut Owners,
    found: BTreeMap<Module, Vec<PathBuf>>,
}

impl<'a, 'o> ModuleTests<'a, 'o> {
    pub(super) fn new(scope: NativeFallbackScope<'a>, owners: &'o mut Owners) -> Self {
        Self {
            scope,
            owners,
            found: BTreeMap::new(),
        }
    }

    /// The tests of every module that holds one of `files`.
    pub(super) fn of<'f>(
        &mut self,
        files: impl Iterator<Item = &'f PathBuf>,
    ) -> Cow<'_, [PathBuf]> {
        let mut modules = BTreeSet::new();
        for file in files {
            let module = self.module(file);
            if !self.found.contains_key(&module) {
                let tests = native_fallback_tests(self.scope, file, self.owners);
                self.found.insert(module.clone(), tests);
            }
            modules.insert(module);
        }
        let mut lists = modules.iter().map(|module| &self.found[module]);
        let first = lists.next().map_or(&[][..], Vec::as_slice);
        let mut rest = lists.flatten().peekable();
        if rest.peek().is_none() {
            return Cow::Borrowed(first);
        }
        let tests: BTreeSet<_> = first.iter().chain(rest).cloned().collect();
        Cow::Owned(tests.into_iter().collect())
    }

    fn module(&self, file: &Path) -> Module {
        let NativeFallbackScope {
            framework,
            root,
            config,
            ..
        } = self.scope;
        match framework {
            TestFramework::Dotnet | TestFramework::Swift => Module::File(file.to_path_buf()),
            _ => Module::Configured(owning_root(framework, root, config, file)),
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
