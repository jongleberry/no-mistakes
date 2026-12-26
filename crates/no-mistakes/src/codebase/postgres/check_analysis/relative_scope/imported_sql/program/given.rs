//! Runs the calls that got a helper's statement before its executor did.

use super::frame::{embedded, Frame};
use super::{Filled, Shared};
use crate::codebase::postgres::{
    compose_sql, run_helper_program, Callee, Callees, EmbeddedSqlOptions, GivenCall, GivenStep,
    ImportedSite, RecoveredSql, Ret, SiteKind, MAX_EMBEDDED_SQL_VARIANTS,
};
use std::path::{Path, PathBuf};

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Shared<'_, R> {
    /// [`Self::fill`] followed by what each later call added to the statement; a
    /// `SiteKind::Given` site starts from empty text without calling `fill`.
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
        let suffixes = self.after(profile, options, from, &site.given)?;
        filled.contributes_sql |= suffixes.iter().any(|suffix| !suffix.sql.is_empty());
        filled.texts = combined(&filled.texts, &suffixes)?;
        Some(filled)
    }

    /// Every text that `steps` may append to the statement, one after the other.
    fn after(
        &mut self,
        profile: usize,
        options: &EmbeddedSqlOptions,
        from: &Path,
        steps: &[GivenStep],
    ) -> Option<Vec<RecoveredSql>> {
        let mut texts = vec![nothing(1)];
        for step in steps {
            let suffixes = match step {
                GivenStep::Call(call) => self.suffixes(profile, options, from, call)?,
                GivenStep::Escaped { .. } => return None,
                GivenStep::Either(left, right) => {
                    let mut either = self.after(profile, options, from, left)?;
                    either.extend(self.after(profile, options, from, right)?);
                    either
                }
            };
            texts = combined(&texts, &suffixes)?;
        }
        Some(texts)
    }

    /// Every text that `call` may append to the statement. `None` when that is
    /// not known, or when the call is repeated and appends something.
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
                if call.value_used
                    && matches!(
                        outcome.ret,
                        Ret::Held(_) | Ret::Param(_) | Ret::TextObj(_, Some(_))
                    )
                {
                    return None;
                }
                let mut suffixes = outcome.suffixes.into_iter();
                suffixes.next().and_then(|(_, suffix)| suffix)
            })
            .collect::<Option<_>>()?;
        let known = !call.repeated || suffixes.iter().all(|suffix| suffix.sql.is_empty());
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

/// Each of `texts` followed by each of `suffixes`. `None` for too many of them.
fn combined(texts: &[RecoveredSql], suffixes: &[RecoveredSql]) -> Option<Vec<RecoveredSql>> {
    let mut all = Vec::new();
    for text in texts {
        for suffix in suffixes {
            let parts = [text.clone(), suffix.clone()];
            let text = compose_sql(parts).unwrap_or_else(|| text.clone());
            if !all.contains(&text) {
                all.push(text);
            }
        }
    }
    if all.len() > MAX_EMBEDDED_SQL_VARIANTS {
        no_mistakes_postgres_engine::embedded::forms_limit::set();
        return None;
    }
    Some(all)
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
