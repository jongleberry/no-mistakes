//! Runs lowered helper programs across modules.
//!
//! A call site's arguments are known only to its own module; a helper may in
//! turn call helpers imported into *its* module. Each nested call resolves
//! through that module's own import bindings, bounded by [`MAX_CALL_DEPTH`]
//! and a cycle check, and memoized per `(root, module, helper, arguments, strict)`.

use super::locate::{Located, Locator};
use super::CheckFileFacts;
use crate::postgres::{
    Callee, Callees, EmbeddedSqlOptions, ImportedSite, Outcome, SiteArg, SiteKind,
};
pub(super) use filled::Filled;
use frame::Frame;
use no_mistakes_core::codebase::check_facts::sql_source_prerequisites::FailedSqlSources;
use no_mistakes_core::codebase::dependencies::extract::ImportedBindingKind;
use no_mistakes_core::codebase::ts_source::FileIdMap;
use no_mistakes_core::fx::FxHashMap;
use std::path::{Path, PathBuf};
use text::{clause_text, hole_text};
mod filled;
mod frame;
mod settle;
mod settle_calls;
mod static_append;
mod summary_text;

mod frozen;
mod given;
mod text;

/// Profile index, executor module, helper module, helper, arguments, strict.
type Key = (usize, PathBuf, PathBuf, String, Vec<SiteArg>, bool);

/// State shared by every frame of one site's execution.
pub(super) struct Shared<'a, R> {
    pub(super) files: &'a FileIdMap<CheckFileFacts>,
    pub(super) locator: Locator<'a, R>,
    cache: FxHashMap<Key, (Option<Vec<Outcome>>, FailedSqlSources, bool)>,
    pub(super) failures: FailedSqlSources,
    static_fragments: Option<static_append::StaticFragments>,
    pub(super) record_poison: super::constants::RecordPoison,
    /// Whether helpers run strictly (see [`run_helper_program`]).
    ///
    /// [`run_helper_program`]: crate::postgres::run_helper_program
    pub(super) strict: bool,
}

impl<'a, R: FnMut(&str, &Path) -> Option<PathBuf>> Shared<'a, R> {
    pub(super) fn new(files: &'a FileIdMap<CheckFileFacts>, locator: Locator<'a, R>) -> Self {
        Self {
            files,
            locator,
            cache: FxHashMap::default(),
            failures: FailedSqlSources::default(),
            static_fragments: None,
            record_poison: Default::default(),
            strict: true,
        }
    }

    /// Declaring module and local name for a helper or selected namespace constant.
    pub(super) fn find(
        &mut self,
        from: &Path,
        name: &str,
        member: Option<&str>,
    ) -> Option<(PathBuf, String)> {
        let file = self.files.get(from)?;
        let import = file
            .ts
            .imported_bindings
            .iter()
            .find(|binding| binding.local == name && !binding.is_type_only);
        let Some(import) = import else {
            return Some((from.to_path_buf(), name.to_string()));
        };
        let exported = match (member, import.kind == ImportedBindingKind::Namespace) {
            (Some(member), true) => member,
            (Some(_), false) => return None,
            (None, _) => &import.imported,
        };
        let target = self.locator.target(&import.specifier, from)?;
        let located = self.locator.locate(&target, exported);
        self.failures.append(&mut self.locator.failures);
        match located {
            Located::Found(origin, local) => Some((origin, local)),
            _ => None,
        }
    }

    /// Every alternative text the helper called at `site` contributes.
    pub(in crate::postgres::check_analysis::relative_scope::imported_sql) fn fill(
        &mut self,
        profile: usize,
        options: &EmbeddedSqlOptions,
        from: &Path,
        site: &ImportedSite,
    ) -> Option<Filled> {
        if site.kind == SiteKind::ConstRecord {
            return super::constants::const_record(self, options, from, site);
        }
        if site.constant.is_none() && site.member.is_some() {
            return frozen::member(self, profile, options, from, site);
        }
        if site.constant.is_some() {
            let is_value_hole = matches!(
                site.kind,
                SiteKind::ConstantHole | SiteKind::ConstantRelationHole
            );
            return super::constants::recovered(self, options, from, site).map(|text| Filled {
                texts: vec![text],
                contributes_sql: !is_value_hole,
                replaces_base: false,
            });
        }
        let Some((base, _)) = site.base() else {
            return self.run_helper(profile, options, from, site);
        };
        // A helper that hands the literal back adds to it. Any other helper
        // read its text into the SQL it returns.
        let mut handed_over = site.clone();
        handed_over.args[base] = SiteArg::Builder;
        self.run_helper(profile, options, from, &handed_over)
            .or_else(|| {
                let filled = self.run_helper(profile, options, from, site)?;
                Some(Filled {
                    replaces_base: true,
                    ..filled
                })
            })
    }

    fn run_helper(
        &mut self,
        profile: usize,
        options: &EmbeddedSqlOptions,
        from: &Path,
        site: &ImportedSite,
    ) -> Option<Filled> {
        // A fixed summary may be the only representation of a helper with
        // defaults. Settle lookup results before choosing that representation.
        // Leave other imports to the program, which knows where SQL is spliced.
        let mut settled;
        let site = if site
            .args
            .iter()
            .any(|arg| matches!(arg, SiteArg::CallResults(_)))
        {
            settled = site.clone();
            let mut frame = Frame::new(self, profile, options, from);
            for arg in &mut settled.args {
                if matches!(arg, SiteArg::CallResults(_)) {
                    *arg = frame
                        .resolve_imports(std::slice::from_ref(arg), false)?
                        .pop()?;
                }
            }
            &settled
        } else {
            site
        };
        if let Some(text) = self.summary_text(options, from, site) {
            return Some(Filled {
                texts: vec![text],
                contributes_sql: true,
                replaces_base: false,
            });
        }
        let strict = self.strict;
        let mut frame = Frame::new(self, profile, options, from);
        let Callee::Done(outcomes) = frame.call(&site.local, &site.args, strict) else {
            return None;
        };
        let builder = site.args.iter().position(|arg| *arg == SiteArg::Builder);
        let mut texts = Vec::new();
        for outcome in outcomes {
            let text = match site.kind {
                SiteKind::Sql => hole_text(outcome, builder, site.value_used)?,
                // A constant hole runs no program: the lookup above fills it or fails.
                SiteKind::ConstantHole | SiteKind::ConstantRelationHole => return None,
                _ => clause_text(outcome, site.kind)?,
            };
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
        (!texts.is_empty()).then_some(Filled {
            texts,
            contributes_sql: true,
            replaces_base: false,
        })
    }
}

#[cfg(test)]
#[path = "program_tests.rs"]
mod program_tests;
