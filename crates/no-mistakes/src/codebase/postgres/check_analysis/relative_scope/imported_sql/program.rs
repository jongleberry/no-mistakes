//! Runs lowered helper programs across modules.
//!
//! A call site's arguments are known only to its own module; a helper may in
//! turn call helpers imported into *its* module. Each nested call resolves
//! through that module's own import bindings, bounded by [`MAX_CALL_DEPTH`]
//! and a cycle check, and memoized per `(root, module, helper, arguments, strict)`.

use super::locate::{Located, Locator};
use super::CheckFileFacts;
use crate::codebase::check_facts::sql_source_prerequisites::FailedSqlSources;
use crate::codebase::dependencies::extract::ImportedBindingKind;
use crate::codebase::postgres::{
    Callee, Callees, EmbeddedSqlOptions, ImportedSite, Outcome, RecoveredSql, SiteArg, SiteKind,
};
use crate::codebase::ts_source::FileIdMap;
use crate::fx::FxHashMap;
use std::path::{Path, PathBuf};
mod frame;
mod frozen;
mod text;
use frame::Frame;
use text::{clause_text, hole_text};

pub(super) struct Filled {
    pub(super) texts: Vec<RecoveredSql>,
    pub(super) contributes_sql: bool,
    /// Each text already holds what the helper read from [`ImportedSite::base`],
    /// so it replaces the literal written before the hole.
    pub(super) replaces_base: bool,
}

/// Profile index, executor module, helper module, helper, arguments, strict.
type Key = (usize, PathBuf, PathBuf, String, Vec<SiteArg>, bool);

/// State shared by every frame of one site's execution.
pub(super) struct Shared<'a, R> {
    pub(super) files: &'a FileIdMap<CheckFileFacts>,
    pub(super) locator: Locator<'a, R>,
    cache: FxHashMap<Key, (Option<Vec<Outcome>>, FailedSqlSources)>,
    pub(super) failures: FailedSqlSources,
    pub(super) record_poison: super::constants::RecordPoison,
    /// Whether helpers run strictly (see [`run_helper_program`]).
    ///
    /// [`run_helper_program`]: crate::codebase::postgres::run_helper_program
    pub(super) strict: bool,
}

impl<'a, R: FnMut(&str, &Path) -> Option<PathBuf>> Shared<'a, R> {
    pub(super) fn new(files: &'a FileIdMap<CheckFileFacts>, locator: Locator<'a, R>) -> Self {
        Self {
            files,
            locator,
            cache: FxHashMap::default(),
            failures: FailedSqlSources::default(),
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
        let exported = match member {
            Some(member) if import.kind == ImportedBindingKind::Namespace => member,
            Some(_) => return None,
            None => &import.imported,
        };
        let target = self.locator.target(&import.specifier, from)?;
        let located = self.locator.locate(&target, exported);
        self.failures.append(&mut self.locator.failures);
        match located {
            Located::Found(origin, local) => Some((origin, local)),
            _ => None,
        }
    }

    /// The fixed-shape summary of an imported helper, which fills a hole with
    /// exactly one text. A helper in the executor's own module has none, and a
    /// summary does not say where a fragment argument goes.
    fn summary_text(
        &mut self,
        options: &EmbeddedSqlOptions,
        from: &Path,
        site: &ImportedSite,
    ) -> Option<RecoveredSql> {
        if site.kind != SiteKind::Sql || site.args.iter().any(SiteArg::holds_fragment) {
            return None;
        }
        let (origin, local) = self.find(from, &site.local, None)?;
        if origin == from {
            return None;
        }
        let (_, embedded) = self
            .files
            .get(&origin)?
            .postgres()
            .embedded_sql
            .iter()
            .find(|(known, _)| known == options)?;
        embedded
            .exported_helpers
            .get(&local)?
            .fill(site, &origin, from)
    }

    /// Every alternative text the helper called at `site` contributes.
    pub(super) fn fill(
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
            let is_value_hole = site.kind == SiteKind::ConstantHole;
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
                SiteKind::PlainClause | SiteKind::ParameterizedMember | SiteKind::ConstRecord => {
                    clause_text(outcome)?
                }
                // A constant hole never runs a helper program; the constant
                // lookup above fills it or leaves the call unresolved.
                SiteKind::ConstantHole => return None,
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

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "program_tests.rs"]
mod program_tests;
