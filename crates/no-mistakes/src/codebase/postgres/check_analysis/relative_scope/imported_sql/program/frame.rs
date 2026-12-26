//! A helper call's bounded view of its module and prepared imports.

use super::Shared;
use crate::codebase::postgres::embedded::helpers::FragmentArg;
use crate::codebase::postgres::{
    run_helper_program, CallArg, Callee, Callees, EmbeddedSqlFileFacts, EmbeddedSqlOptions,
    HelperProgram, SiteArg, MAX_CALL_DEPTH,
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
        let resolved;
        let args = if args.iter().any(has_imported) {
            resolved = args
                .iter()
                .map(|arg| self.resolve_imported(arg))
                .collect::<Vec<_>>();
            &resolved
        } else {
            args
        };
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
        // The cached `limited` must be this helper execution's own: an earlier
        // over-limit multiplication in the same completion leaves the note set,
        // and a replay would then blame a helper that never hit the limit. The
        // prior state is restored afterwards so the completion-level read still
        // sees every hit.
        let prior = no_mistakes_postgres_engine::embedded::forms_limit::hit();
        no_mistakes_postgres_engine::embedded::forms_limit::clear();
        let outcomes = run_helper_program(&program, args, stamp, &mut child, strict);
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

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Frame<'_, '_, '_, R> {
    /// The argument with every [`SiteArg::Imported`] settled against the export
    /// of its module: a proven scalar binds, a fragment with known text is
    /// read, and anything the scan cannot prove stays hidden so the helper
    /// refuses the text instead of binding a lock away.
    fn resolve_imported(&mut self, arg: &SiteArg) -> SiteArg {
        match arg {
            SiteArg::Imported(name) => self.settle_import(name),
            SiteArg::Object(props) => SiteArg::Object(self.settle_props(props)),
            SiteArg::OpenObject(props) => SiteArg::OpenObject(self.settle_props(props)),
            SiteArg::Array(items) => SiteArg::Array(
                items
                    .iter()
                    .map(|item| self.resolve_imported(item))
                    .collect(),
            ),
            _ => arg.clone(),
        }
    }

    fn settle_props(&mut self, props: &[(String, SiteArg)]) -> Vec<(String, SiteArg)> {
        props
            .iter()
            .map(|(key, value)| (key.clone(), self.resolve_imported(value)))
            .collect()
    }

    fn settle_import(&mut self, name: &str) -> SiteArg {
        let file = self.file.clone();
        let Some((origin, local)) = self.shared.find(&file, name, None) else {
            return SiteArg::Scalar;
        };
        if origin == file {
            return SiteArg::Scalar;
        }
        let Some(embedded) = embedded(self.shared, self.options, &origin) else {
            return SiteArg::Scalar;
        };
        match embedded.exported_constants.get(&local) {
            Some(constant) if constant.fragment => {
                if constant.sql.sql.is_empty()
                    || crate::codebase::postgres::embedded::helpers::sentinel::contains(
                        &constant.sql.sql,
                    )
                {
                    SiteArg::Hidden
                } else {
                    SiteArg::Fragment(FragmentArg(Box::new(constant.sql.clone())))
                }
            }
            _ => SiteArg::Scalar,
        }
    }

    fn constant_is_scalar(&mut self, name: &str, member: Option<&str>) -> bool {
        let file = self.file.clone();
        // A member selects an export only through a namespace import. A named
        // import already is the export; its own properties are reads of it.
        let namespace = self.shared.files.get(&file).is_some_and(|facts| {
            facts.ts.imported_bindings.iter().any(|binding| {
                binding.local == name
                    && !binding.is_type_only
                    && binding.kind
                        == crate::codebase::dependencies::extract::ImportedBindingKind::Namespace
            })
        });
        if namespace && member.is_none() {
            // The namespace object itself is no scalar: each member answers
            // for itself through `scalar_member_constant`. Treating it as one
            // would bind a fragment it re-exports as a plain value.
            return false;
        }
        let member = member.filter(|_| namespace);
        let Some((origin, local)) = self.shared.find(&file, name, member) else {
            return true;
        };
        if origin == file {
            return false;
        }
        let Some(embedded) = embedded(self.shared, self.options, &origin) else {
            return true;
        };
        embedded
            .exported_constants
            .get(&local)
            .is_none_or(|constant| !constant.fragment)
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
    Some(&profiles.find(|(known, _)| known == options)?.1)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "frame_tests.rs"]
mod tests;

/// Whether the argument names an import whose export the completion must read.
fn has_imported(arg: &SiteArg) -> bool {
    match arg {
        SiteArg::Imported(_) => true,
        SiteArg::Object(props) | SiteArg::OpenObject(props) => {
            props.iter().any(|(_, value)| has_imported(value))
        }
        SiteArg::Array(items) => items.iter().any(has_imported),
        _ => false,
    }
}
