//! Blocks nested directly in the body add no level of their own.
use super::Ctx;
use crate::source::types::PostgresSqlProceduralOccurrence as Occurrence;
use std::borrow::Cow;
use std::collections::BTreeSet;

/// A block reached through blocks alone: the offset of its `BEGIN` and the
/// source ranges of the words that open and close it.
pub(in crate::source) struct Block {
    pub begin: usize,
    pub words: [(usize, usize); 2],
}

/// What is known where a block opens.
pub(super) struct Open {
    begin: usize,
    label: usize,
    direct: bool,
    labels: (bool, usize),
}

impl Open {
    pub(super) fn at(ctx: &Ctx<'_>, begin: usize) -> Self {
        Self {
            begin,
            label: ctx.statement_start.min(begin),
            direct: ctx.controls == 0,
            labels: (ctx.label_invalid, ctx.label_mismatches.len()),
        }
    }

    /// Record the block whose `END` is at `end`. PostgreSQL rejects labels
    /// that do not match, so such a block stays whole.
    pub(super) fn close(self, ctx: &mut Ctx<'_>, end: usize) {
        if !self.direct || self.labels != (ctx.label_invalid, ctx.label_mismatches.len()) {
            return;
        }
        let offsets = |(start, end)| {
            let span = (ctx.span)(start, end);
            (span.start.offset, span.end.offset)
        };
        let block = Block {
            begin: offsets((self.begin, self.begin)).0,
            words: [(self.label, self.begin), (end, ctx.index - 1)].map(offsets),
        };
        ctx.blocks.push(block);
    }
}

/// The occurrences with each nested block replaced by what it holds.
pub(in crate::source) fn unwrap<'a>(
    occurrences: &'a [Occurrence],
    blocks: &[Block],
) -> Cow<'a, [Occurrence]> {
    fn push(occurrences: &[Occurrence], begins: &BTreeSet<usize>, out: &mut Vec<Occurrence>) {
        for occurrence in occurrences {
            if begins.contains(&occurrence.span.start.offset) {
                push(&occurrence.occurrences, begins, out);
            } else {
                out.push(occurrence.clone());
            }
        }
    }
    if blocks.is_empty() {
        return Cow::Borrowed(occurrences);
    }
    let begins = blocks.iter().map(|block| block.begin).collect();
    let mut out = Vec::new();
    push(occurrences, &begins, &mut out);
    Cow::Owned(out)
}
