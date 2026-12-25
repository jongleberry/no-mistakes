//! A helper call's bounded view of its module and prepared imports.

use super::Shared;
use crate::codebase::postgres::{
    run_helper_program, Callee, Callees, EmbeddedSqlFileFacts, EmbeddedSqlOptions, HelperProgram,
    SiteArg, MAX_CALL_DEPTH,
};
use std::path::{Path, PathBuf};

/// One module's view while its helper runs.
pub(super) struct Frame<'s, 'a, 'o, R> {
    pub(super) shared: &'s mut Shared<'a, R>,
    pub(super) profile: usize,
    pub(super) options: &'o EmbeddedSqlOptions,
    /// The module whose executor is being completed.
    pub(super) root: PathBuf,
    pub(super) file: PathBuf,
    pub(super) depth: u8,
    pub(super) stack: Vec<(PathBuf, String)>,
}

impl<'s, 'a, 'o, R> Frame<'s, 'a, 'o, R> {
    pub(super) fn new(
        shared: &'s mut Shared<'a, R>,
        profile: usize,
        options: &'o EmbeddedSqlOptions,
        from: &Path,
    ) -> Self {
        Self {
            shared,
            profile,
            options,
            root: from.to_path_buf(),
            file: from.to_path_buf(),
            depth: 0,
            stack: Vec::new(),
        }
    }
}

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Callees for Frame<'_, '_, '_, R> {
    fn call(&mut self, name: &str, args: &[SiteArg], strict: bool) -> Callee {
        if self.depth >= MAX_CALL_DEPTH {
            return Callee::Failed;
        }
        let Some((origin, local)) = self.shared.find(&self.file, name, None) else {
            return Callee::Unresolved;
        };
        if self
            .stack
            .iter()
            .any(|(file, known)| *file == origin && *known == local)
        {
            return Callee::Failed;
        }
        let key = (
            self.profile,
            self.root.clone(),
            origin.clone(),
            local.clone(),
            args.to_vec(),
            strict,
        );
        let program = helper_program(self.shared, self.options, &origin, &local);
        if let Some((outcomes, failures)) = self.shared.cache.get(&key) {
            self.shared.failures.extend(failures.iter().cloned());
            return match (outcomes, program) {
                (Some(outcomes), _) => Callee::Done(outcomes.clone()),
                (None, Some(program)) => program.failure(),
                (None, None) => Callee::Failed,
            };
        }
        let Some(program) = program else {
            let facts = embedded(self.shared, self.options, &origin);
            let silent = facts.is_some_and(|facts| facts.silent_functions.contains(&local));
            return Callee::without_program(silent);
        };
        let mut stack = self.stack.clone();
        stack.push((origin.clone(), local));
        let previous = std::mem::take(&mut self.shared.failures);
        let mut child = Frame {
            shared: &mut *self.shared,
            profile: self.profile,
            options: self.options,
            root: self.root.clone(),
            file: origin.clone(),
            depth: self.depth + 1,
            stack,
        };
        let stamp = (origin != self.root).then_some(origin.as_path());
        let outcomes = run_helper_program(&program, args, stamp, &mut child, strict);
        self.shared
            .cache
            .insert(key, (outcomes.clone(), self.shared.failures.clone()));
        self.shared.failures.extend(previous);
        outcomes.map_or_else(|| program.failure(), Callee::Done)
    }

    /// Imported plain values are scalar constants of the helper's module.
    /// A fragment or a value the export scan does not prove stays unbound,
    /// since the helper may splice it. A same-file name keeps the machine's
    /// own answer, since its constants lower ahead of time.
    fn scalar_constant(&mut self, name: &str) -> bool {
        self.constant_is_scalar(name, None)
    }

    fn scalar_member_constant(&mut self, name: &str, member: &str) -> bool {
        self.constant_is_scalar(name, Some(member))
    }
}

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Frame<'_, '_, '_, R> {
    fn constant_is_scalar(&mut self, name: &str, member: Option<&str>) -> bool {
        let file = self.file.clone();
        let Some((origin, local)) = self.shared.find(&file, name, member) else {
            return false;
        };
        if origin == file {
            return false;
        }
        let Some(embedded) = embedded(self.shared, self.options, &origin) else {
            return false;
        };
        embedded
            .exported_constants
            .get(&local)
            .is_some_and(|constant| !constant.fragment)
    }
}

pub(super) fn helper_program<R>(
    shared: &Shared<'_, R>,
    options: &EmbeddedSqlOptions,
    origin: &Path,
    local: &str,
) -> Option<std::sync::Arc<HelperProgram>> {
    let facts = embedded(shared, options, origin)?;
    facts.exported_programs.get(local).cloned()
}

fn embedded<'a, R>(
    shared: &Shared<'a, R>,
    options: &EmbeddedSqlOptions,
    origin: &Path,
) -> Option<&'a EmbeddedSqlFileFacts> {
    let facts = shared.files.get(origin)?.postgres();
    let mut profiles = facts.embedded_sql.iter();
    Some(&profiles.find(|(known, _)| known == options)?.1)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "frame_tests.rs"]
mod tests;
