use crate::codebase::postgres::embedded::{CallSqlFragment, CallSqlPrefixEnd};
use crate::codebase::postgres::EmbeddedSqlFileFacts;
use crate::fx::FxHashMap;

#[derive(Default)]
pub(super) struct Appends<'a> {
    prefixes: FxHashMap<&'a str, CallSqlPrefixEnd>,
    sites: FxHashMap<(u32, &'a str), Entry<'a>>,
}

struct Entry<'a> {
    origin: Option<&'a CallSqlFragment>,
    possible: bool,
}

impl<'a> Appends<'a> {
    pub(super) fn collect(file: &'a EmbeddedSqlFileFacts) -> Self {
        let mut appends = Self::default();
        for fragment in file.call_fragments.values().flatten() {
            let Some(site) = fragment.append_site else {
                continue;
            };
            let possible = fragment.context_sql.as_deref().is_none_or(|context| {
                appends
                    .preceding(fragment, context)
                    .active_sql_start(&fragment.sql)
                    .is_some()
            });
            appends
                .sites
                .entry((site, &fragment.sql))
                .and_modify(|entry| {
                    entry.possible |= possible;
                    if entry
                        .origin
                        .is_some_and(|other| other.span != fragment.span)
                    {
                        entry.origin = None;
                    }
                })
                .or_insert(Entry {
                    origin: Some(fragment),
                    possible,
                });
        }
        appends
    }

    pub(super) fn possible(&self, site: Option<u32>, sql: &str) -> bool {
        site.and_then(|site| self.sites.get(&(site, sql)))
            .is_none_or(|entry| entry.possible)
    }

    pub(super) fn origin(&self, site: Option<u32>, sql: &str) -> Option<&'a CallSqlFragment> {
        self.sites.get(&(site?, sql))?.origin
    }

    pub(super) fn preceding(
        &mut self,
        fragment: &CallSqlFragment,
        context: &'a str,
    ) -> CallSqlPrefixEnd {
        fragment.preceding_tokens.unwrap_or_else(|| {
            *self
                .prefixes
                .entry(context)
                .or_insert_with(|| CallSqlPrefixEnd::from_sql(context))
        })
    }
}
