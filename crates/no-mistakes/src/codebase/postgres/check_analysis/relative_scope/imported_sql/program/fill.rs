//! The cross-module fill of an imported call site.

use super::frame::Frame;
use super::frozen;
use super::text::{clause_text, hole_text};
use super::{Filled, Shared};
use crate::codebase::postgres::{
    Callee, Callees, EmbeddedSqlOptions, ImportedSite, SiteArg, SiteKind,
};
use std::path::{Path, PathBuf};

impl<'a, R: FnMut(&str, &Path) -> Option<PathBuf>> Shared<'a, R> {
    /// Every alternative text the helper called at `site` contributes.
    pub(in crate::codebase::postgres::check_analysis::relative_scope::imported_sql) fn fill(
        &mut self,
        profile: usize,
        options: &EmbeddedSqlOptions,
        from: &Path,
        site: &ImportedSite,
    ) -> Option<Filled> {
        if site.kind == SiteKind::ConstRecord {
            return super::super::constants::const_record(self, options, from, site);
        }
        if site.constant.is_none() && site.member.is_some() {
            return frozen::member(self, profile, options, from, site);
        }
        if site.constant.is_some() {
            let is_value_hole = site.kind == SiteKind::ConstantHole;
            return super::super::constants::recovered(self, options, from, site).map(|text| {
                Filled {
                    texts: vec![text],
                    contributes_sql: !is_value_hole,
                    replaces_base: false,
                }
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
                // A constant hole runs no program: the lookup above fills it or fails.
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
