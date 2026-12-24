//! Runs the calls that got a helper's statement before its executor did.

use super::frame::{embedded, Frame};
use super::{Filled, Shared};
use crate::codebase::postgres::{
    compose_sql, run_helper_program, Callee, Callees, EmbeddedSqlOptions, GivenCall, ImportedSite,
    RecoveredSql, Ret, SiteKind, MAX_EMBEDDED_SQL_VARIANTS,
};
use std::path::{Path, PathBuf};

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Shared<'_, R> {
    /// [`Self::fill`], followed by what each later call added to the statement.
    /// `sites` are all sites of the same executor call.
    pub(in super::super) fn fill_given(
        &mut self,
        profile: usize,
        options: &EmbeddedSqlOptions,
        from: &Path,
        site: &ImportedSite,
        sites: &[(usize, ImportedSite)],
    ) -> Option<Filled> {
        let (mut filled, returned) = match site.kind {
            SiteKind::Given(index) => (
                Filled {
                    texts: vec![nothing(site.line)],
                    contributes_sql: false,
                    replaces_base: false,
                },
                &sites.iter().find(|(known, _)| *known == index)?.1,
            ),
            _ => (self.fill(profile, options, from, site)?, site),
        };
        if site.given.is_empty() || self.returns_string(profile, options, from, returned) {
            return Some(filled);
        }
        for call in &site.given {
            let suffixes = self.suffixes(profile, options, from, call)?;
            filled.contributes_sql |= suffixes.iter().any(|suffix| !suffix.sql.is_empty());
            let mut texts = Vec::new();
            for text in &filled.texts {
                for suffix in &suffixes {
                    let parts = [text.clone(), suffix.clone()];
                    let text = compose_sql(parts).unwrap_or_else(|| text.clone());
                    if !texts.contains(&text) {
                        texts.push(text);
                    }
                }
            }
            if texts.len() > MAX_EMBEDDED_SQL_VARIANTS {
                return None;
            }
            filled.texts = texts;
        }
        Some(filled)
    }

    /// Every text that `call` may append to the statement. `None` when that is
    /// not known, or when the call may not run and would append something.
    fn suffixes(
        &mut self,
        profile: usize,
        options: &EmbeddedSqlOptions,
        from: &Path,
        call: &GivenCall,
    ) -> Option<Vec<RecoveredSql>> {
        // The walk could not tell yet that this callee is an executor.
        let executes = embedded(self, options, from)?
            .call_spans
            .contains(&call.span);
        if executes {
            return Some(vec![nothing(1)]);
        }
        let strict = self.strict;
        let mut frame = Frame::new(self, profile, options, from);
        let outcomes = run_helper_program(&call.program, &call.args, None, &mut frame, strict)?;
        let suffixes: Vec<_> = outcomes
            .into_iter()
            .map(|outcome| {
                let mut suffixes = outcome.suffixes.into_iter();
                suffixes.next().and_then(|(_, suffix)| suffix)
            })
            .collect::<Option<_>>()?;
        let known = !call.conditional || suffixes.iter().all(|suffix| suffix.sql.is_empty());
        (known && !suffixes.is_empty()).then_some(suffixes)
    }

    /// Whether a helper returns a string, which is copied: no call that gets it
    /// can change the text the caller has.
    fn returns_string(
        &mut self,
        profile: usize,
        options: &EmbeddedSqlOptions,
        from: &Path,
        site: &ImportedSite,
    ) -> bool {
        let strict = self.strict;
        let mut frame = Frame::new(self, profile, options, from);
        let Callee::Done(outcomes) = frame.call(&site.local, &site.args, strict) else {
            return false;
        };
        outcomes
            .iter()
            .all(|outcome| matches!(outcome.ret, Ret::Str(..)))
    }
}

fn nothing(line: u32) -> RecoveredSql {
    RecoveredSql {
        sql: String::new(),
        line,
        positions: Vec::new(),
        origins: Vec::new(),
        invocations: Default::default(),
    }
}
