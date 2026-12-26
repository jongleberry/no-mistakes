use super::super::ScopeVisitor;
use super::MAX_PREFIX_BYTES;
use crate::embedded::{
    placeholders, CallSqlFragment, CallSqlFragmentAssembly, MAX_EMBEDDED_SQL_VARIANTS,
};

#[derive(Clone, Default)]
pub(super) struct BuilderTrace {
    pub(super) prefix: Option<String>,
    pub(super) alt_prefixes: Vec<String>,
    pub(super) opaque_end: bool,
    pub(super) fragments: Vec<CallSqlFragment>,
    pub(super) decl_depth: (usize, usize),
}

impl BuilderTrace {
    pub(super) fn from_fragments(fragments: Vec<CallSqlFragment>) -> Self {
        let mut executable = fragments
            .iter()
            .filter(|item| item.assembly != CallSqlFragmentAssembly::TrailingPiece);
        if executable.clone().any(|item| item.append_site.is_some()) {
            let opaque_end = executable
                .clone()
                .next_back()
                .is_some_and(|item| item.assembly == CallSqlFragmentAssembly::Opaque);
            let prefix = executable.try_fold(String::new(), |mut prefix, item| {
                if prefix.len() + item.sql.len() > MAX_PREFIX_BYTES {
                    return None;
                }
                prefix.push_str(&item.sql);
                Some(prefix)
            });
            return Self {
                prefix: prefix.filter(|prefix| !prefix.is_empty()),
                alt_prefixes: Vec::new(),
                opaque_end,
                fragments,
                decl_depth: (0, 0),
            };
        }
        let single = executable.clone().count() == 1;
        let mut fitting = executable
            .filter(|item| item.sql.len() <= MAX_PREFIX_BYTES)
            .map(|item| item.sql.clone());
        let (prefix, alt_prefixes) = if single {
            (fitting.next(), Vec::new())
        } else {
            (None, fitting.collect())
        };
        Self {
            prefix,
            alt_prefixes,
            fragments,
            ..Default::default()
        }
    }

    pub(super) fn merge(&mut self, other: Self) {
        if self.fragments.is_empty() && self.prefix.is_none() && self.alt_prefixes.is_empty() {
            *self = other;
            return;
        }
        let mut prefixes = Vec::new();
        for p in self
            .prefix
            .take()
            .into_iter()
            .chain(self.alt_prefixes.drain(..))
            .chain(other.prefix)
            .chain(other.alt_prefixes)
        {
            if !prefixes.contains(&p) && prefixes.len() < MAX_EMBEDDED_SQL_VARIANTS {
                prefixes.push(p);
            }
        }
        if prefixes.len() == 1 {
            self.prefix = prefixes.pop();
        } else {
            self.alt_prefixes = prefixes;
        }
        self.fragments.extend(other.fragments);
        self.opaque_end |= other.opaque_end;
    }
}

pub(super) fn relation_prefix(context: &str, relation: &str) -> Option<String> {
    (context.len() + relation.len() <= MAX_PREFIX_BYTES).then(|| format!("{context}{relation}"))
}

pub(super) fn relation_prefixes(
    context: &str,
    relations: &[String],
) -> (Option<String>, Vec<String>) {
    if let [relation] = relations {
        (relation_prefix(context, relation), Vec::new())
    } else {
        (
            None,
            relations
                .iter()
                .filter_map(|relation| relation_prefix(context, relation))
                .collect(),
        )
    }
}

pub(super) fn extend_prefix(
    trace: &mut BuilderTrace,
    added: &[CallSqlFragment],
    straight_line: bool,
) {
    if !straight_line {
        return;
    }
    let executable = added
        .iter()
        .filter(|item| item.assembly != CallSqlFragmentAssembly::TrailingPiece);
    let count = executable.clone().count();
    if count == 0 {
        return;
    }
    if trace.alt_prefixes.is_empty() {
        if let Some(fragment) = executable.clone().next().filter(|_| count == 1) {
            trace.prefix = trace.prefix.take().and_then(|mut prefix| {
                if prefix.len() + fragment.sql.len() > MAX_PREFIX_BYTES {
                    return None;
                }
                prefix.push_str(&fragment.sql);
                Some(prefix)
            });
        } else if count <= MAX_EMBEDDED_SQL_VARIANTS {
            if let Some(base) = trace.prefix.take() {
                trace.alt_prefixes = executable
                    .filter_map(|fragment| relation_prefix(&base, &fragment.sql))
                    .collect();
            }
        }
        return;
    }
    let mut next = Vec::new();
    for p in trace.prefix.iter().chain(&trace.alt_prefixes) {
        let mut matched = false;
        for frag in executable
            .clone()
            .filter(|f| f.context_sql.as_deref() == Some(p.as_str()))
        {
            matched = true;
            if p.len() + frag.sql.len() <= MAX_PREFIX_BYTES
                && next.len() < MAX_EMBEDDED_SQL_VARIANTS
            {
                let candidate = format!("{p}{}", frag.sql);
                if !next.contains(&candidate) {
                    next.push(candidate);
                }
            }
        }
        if !matched && next.len() < MAX_EMBEDDED_SQL_VARIANTS && !next.contains(p) {
            next.push(p.clone());
        }
    }
    trace.prefix = None;
    trace.alt_prefixes = next;
}

pub(crate) fn publish_call_fragments(fragments: &mut [CallSqlFragment]) {
    for fragment in fragments {
        fragment.sql = placeholders::publish_placeholders(
            crate::embedded::helpers::sentinel::replace_with_placeholders(&fragment.sql),
        );
        if let Some(context) = fragment.context_sql.take() {
            let context = crate::embedded::helpers::sentinel::replace_with_placeholders(&context);
            fragment.context_sql = Some(placeholders::publish_placeholders(context));
        }
    }
}

impl ScopeVisitor<'_> {
    /// Records an append whose argument cannot be recovered, so `blocks_narrowing`
    /// sees it at its position. See the rule doc, "Split statements".
    pub(super) fn push_opaque_marker(
        &mut self,
        key: (usize, String),
        marker: CallSqlFragment,
        prefix: Option<String>,
    ) {
        let trace = self.call_fragment_state.builders.entry(key).or_default();
        if trace.prefix.is_none() {
            trace.prefix = prefix;
        }
        trace.opaque_end = true;
        trace.fragments.push(marker);
    }
}
