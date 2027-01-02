//! A helper call's bounded view of its module and prepared imports.

use super::Shared;
use crate::postgres::{
    run_helper_program, CallArg, Callee, Callees, EmbeddedSqlFileFacts, EmbeddedSqlOptions,
    HelperProgram, RecoveredSql, SiteArg, MAX_CALL_DEPTH,
};
use crate::CheckFileFactsPostgresExt as _;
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
        let resolved;
        let args = if args.iter().any(SiteArg::holds_imported) {
            let Some(values) = self.resolve_imports(args, false) else {
                return Callee::Failed;
            };
            resolved = values;
            &resolved
        } else {
            args
        };
        if self
            .stack
            .iter()
            .any(|(file, known)| *file == origin && *known == local)
        {
            return Callee::Failed;
        }
        // A loose retry must never destructure unknown values. For a local
        // call with only proven data, reuse the strict execution even where
        // the SQL position itself required a placeholder.
        let strict = strict
            || (origin == self.file
                && args.iter().any(|arg| matches!(arg, SiteArg::Object(_)))
                && args.iter().all(SiteArg::is_data));
        let key = (
            self.profile,
            self.root.clone(),
            origin.clone(),
            local.clone(),
            args.to_vec(),
            strict,
        );
        let program = helper_program(self.shared, self.options, &origin, &local);
        if let Some((outcomes, failures, limited)) = self.shared.cache.get(&key) {
            self.shared.failures.extend(failures.iter().cloned());
            if *limited {
                no_mistakes_postgres_engine::embedded::forms_limit::set();
            }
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
        stack.push((origin.clone(), local.clone()));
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
        // The cached `limited` must be this helper execution's own: an earlier
        // over-limit multiplication in the same completion leaves the note set,
        // and a replay would then blame a helper that never hit the limit. The
        // prior state is restored afterwards so the completion-level read still
        // sees every hit.
        let prior = no_mistakes_postgres_engine::embedded::forms_limit::hit();
        no_mistakes_postgres_engine::embedded::forms_limit::clear();
        let outcomes = if program.frozen_strings.is_empty() {
            run_helper_program(&program, args, stamp, &mut child, strict)
        } else {
            super::frozen::strings(&program, args, stamp)
        };
        let limited = no_mistakes_postgres_engine::embedded::forms_limit::hit();
        if prior {
            no_mistakes_postgres_engine::embedded::forms_limit::set();
        }
        self.shared.cache.insert(
            key,
            (outcomes.clone(), self.shared.failures.clone(), limited),
        );
        self.shared.failures.extend(previous);
        outcomes.map_or_else(|| program.failure(), Callee::Done)
    }

    fn external_scalar(&mut self, name: &str) -> bool {
        matches!(
            self.external_call(&self.file.clone(), name),
            SiteArg::ProvenScalar
        )
    }

    /// An imported value is scalar unless its export is, holds or may be a
    /// fragment — the same question a template written at the executor asks.
    /// A same-file name keeps the machine's own answer, since its constants
    /// lower ahead of time.
    fn scalar_constant(&mut self, name: &str) -> bool {
        self.constant_is_scalar(name, None)
    }

    fn scalar_member_constant(&mut self, name: &str, member: &str) -> bool {
        self.constant_is_scalar(name, Some(member))
    }

    fn constant_fragment(&mut self, name: &str, member: Option<&str>) -> Option<RecoveredSql> {
        self.exported_constant_fragment(name, member)
    }

    fn keeps_builders(&mut self, name: &str, args: &[CallArg]) -> bool {
        let Some((origin, local)) = self.shared.find(&self.file, name, None) else {
            return false;
        };
        embedded(self.shared, self.options, &origin).is_some_and(|facts| {
            let program = facts.exported_programs.get(&local);
            facts.silent_functions.contains(&local)
                || program.is_some_and(|program| program.keeps_builders_with(args))
        })
    }
}

pub(super) fn helper_program<R>(
    shared: &Shared<'_, R>,
    options: &EmbeddedSqlOptions,
    origin: &Path,
    local: &str,
) -> Option<std::sync::Arc<HelperProgram>> {
    let facts = embedded(shared, options, origin)?;
    facts
        .exported_programs
        .get(local)
        .filter(|program| !program.read_only)
        .cloned()
}

pub(super) fn embedded<'a, R>(
    shared: &Shared<'a, R>,
    options: &EmbeddedSqlOptions,
    origin: &Path,
) -> Option<&'a EmbeddedSqlFileFacts> {
    let facts = shared.files.get(origin)?.postgres();
    let mut profiles = facts.embedded_sql.iter();
    Some(&profiles.find(|(known, _)| known.as_ref() == options)?.1)
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;
