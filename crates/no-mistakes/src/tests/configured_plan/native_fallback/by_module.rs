use super::super::native_fallback_lang::owning_roots;
use super::{NativeFallbackScope, Path, PathBuf, TestFramework};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// What decides the fallback tests of a changed file.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Module {
    /// The configured packages, modules or apps that own the file or a directory-link alias of it.
    Configured(BTreeSet<String>),
    /// .NET projects and Swift manifests have tests of their own.
    File(PathBuf),
}

/// The fallback tests of each module, looked up once per plan.
pub(super) struct ModuleTests<'a, F> {
    scope: NativeFallbackScope<'a>,
    look_up: F,
    found: BTreeMap<Module, Vec<PathBuf>>,
    pub(super) full_suite: bool,
}

impl<'a, F: FnMut(&Path) -> Vec<PathBuf>> ModuleTests<'a, F> {
    pub(super) fn new(scope: NativeFallbackScope<'a>, look_up: F) -> Self {
        Self {
            scope,
            look_up,
            found: BTreeMap::new(),
            full_suite: false,
        }
    }

    /// The tests of the module of `changed` and of the modules of `extra`.
    ///
    /// For Go, `extra` holds program folders whose lack of tests says nothing
    /// about other modules, so only `changed` can ask for the full suite. For
    /// other languages (such as Python unknown-user files), an `extra` file in
    /// a module without tests also triggers the full suite when allowed.
    pub(super) fn of(&mut self, changed: &Path, extra: &BTreeSet<PathBuf>) -> Cow<'_, [PathBuf]> {
        let own = self.find(changed);
        if self.scope.allow_full_suite_fallback && self.found[&own].is_empty() {
            self.full_suite = true;
            return Cow::Borrowed(self.scope.all_tests);
        }
        let mut modules: BTreeSet<_> = extra.iter().map(|folder| self.find(folder)).collect();
        modules.remove(&own);
        if self.scope.allow_full_suite_fallback
            && self.scope.framework != TestFramework::Go
            && modules.iter().any(|module| self.found[module].is_empty())
        {
            self.full_suite = true;
            return Cow::Borrowed(self.scope.all_tests);
        }
        let own = self.found[&own].as_slice();
        let mut others = modules
            .iter()
            .flat_map(|module| &self.found[module])
            .peekable();
        if others.peek().is_none() {
            return Cow::Borrowed(own);
        }
        let tests: BTreeSet<_> = own.iter().chain(others).cloned().collect();
        Cow::Owned(tests.into_iter().collect())
    }

    fn find(&mut self, file: &Path) -> Module {
        let module = self.module(file);
        if !self.found.contains_key(&module) {
            let tests = (self.look_up)(file);
            self.found.insert(module.clone(), tests);
        }
        module
    }

    fn module(&self, file: &Path) -> Module {
        let NativeFallbackScope {
            framework,
            root,
            config,
            links,
            ..
        } = self.scope;
        match framework {
            TestFramework::Dotnet | TestFramework::Swift => Module::File(file.to_path_buf()),
            _ => Module::Configured(owning_roots(framework, root, config, file, links)),
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
