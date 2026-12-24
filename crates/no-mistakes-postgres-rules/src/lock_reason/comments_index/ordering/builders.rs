use super::super::CommentIndex;
use no_mistakes_postgres_engine::fx::FxHashMap;
use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;
use no_mistakes_postgres_engine::{
    EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlKind, EmbeddedSqlSourcePosition,
    SqlByteOrigins,
};

type Span = (u32, u32);

/// Which SQL of one executor call a source marker covers.
#[derive(Debug, Clone, Default)]
pub struct SourceWaiver {
    /// A marker at the executor call covers whatever it runs.
    pub call: bool,
    /// One entry per statement alternative, from markers where it is written.
    pub versions: Vec<bool>,
}

impl SourceWaiver {
    pub fn version(&self, index: usize) -> bool {
        self.call || self.versions.get(index).copied().unwrap_or(false)
    }

    pub fn whole(&self) -> bool {
        self.call || !self.versions.is_empty() && self.versions.iter().all(|waived| *waived)
    }
}

/// For each call and alternative, the part that each statement of this file
/// writes. `None` when some of the text comes from elsewhere.
pub(super) fn written_parts(
    index: &CommentIndex,
    syntax: &LockReasonSyntax,
    file: &EmbeddedSqlFileFacts,
) -> Vec<Vec<Option<Vec<Span>>>> {
    // Two names on one line cannot be told apart.
    let mut declared = FxHashMap::default();
    for &(name, text) in &syntax.declared_text {
        declared
            .entry(index.position(name as usize).0 as u32)
            .and_modify(|text| *text = None)
            .or_insert(text);
    }
    file.calls
        .iter()
        .map(|call| versions(index, &declared, call))
        .collect()
}

fn versions(
    index: &CommentIndex,
    declared: &FxHashMap<u32, Option<Span>>,
    call: &EmbeddedSqlCall,
) -> Vec<Option<Vec<Span>>> {
    // SQL held in a constant has the line of its name, not byte origins.
    if call.kind == EmbeddedSqlKind::ImmutableLocal && call.sql_source_offsets.is_empty() {
        let line = call.declaration_line;
        let text = line.and_then(|line| declared.get(&line).copied().flatten());
        return vec![text.map(|span| vec![span])];
    }
    if call.variants.is_empty() {
        let positions = &call.sql_source_positions;
        return vec![(!call.is_unanalyzable())
            .then(|| parts(index, &call.sql_source_offsets, positions))
            .flatten()];
    }
    call.variants
        .iter()
        .map(|variant| {
            (!variant.variants_truncated)
                .then(|| {
                    parts(
                        index,
                        &variant.sql_source_offsets,
                        &variant.sql_source_positions,
                    )
                })
                .flatten()
        })
        .collect()
}

fn parts(
    index: &CommentIndex,
    origins: &SqlByteOrigins,
    positions: &[EmbeddedSqlSourcePosition],
) -> Option<Vec<Span>> {
    if positions.iter().any(|at| at.source_path.is_some()) {
        return None;
    }
    let mut parts: Vec<(Span, Span)> = Vec::new();
    let mut previous = None;
    for at in 0..origins.len() {
        let origin = origins.get(at).filter(|&origin| origin != 0)?;
        // A run of source text stays in the statement it started in.
        let runs_on = previous.is_some_and(|last| origin == last || origin == last + 1);
        previous = Some(origin);
        if runs_on {
            let (_, span) = parts.last_mut()?;
            *span = (span.0.min(origin), span.1.max(origin + 1));
            continue;
        }
        let (start, end, _) = index.statement_at(origin)?;
        let known = parts
            .iter()
            .position(|(statement, _)| *statement == (start, end));
        let (statement, span) =
            known.map_or(((start, end), (origin, origin + 1)), |at| parts.remove(at));
        parts.push((statement, (span.0.min(origin), span.1.max(origin + 1))));
    }
    (!parts.is_empty()).then(|| parts.into_iter().map(|(_, span)| span).collect())
}
