use super::word;
use sqlparser::tokenizer::{Location, Span, TokenWithSpan};

#[derive(Default)]
pub(in crate::migration) struct PolicySpans {
    pub(in crate::migration) do_blocks: Vec<Span>,
    transaction_barriers: Vec<Location>,
}

impl PolicySpans {
    pub(super) fn record(&mut self, statement: &[&TokenWithSpan], procedural: bool) {
        let Some((first, last)) = statement.first().zip(statement.last()) else {
            return;
        };
        if procedural {
            return;
        }
        let is_do = word(first, "DO");
        if is_do {
            self.do_blocks
                .push(Span::new(first.span.start, last.span.end));
        }
        if is_do || word(first, "VACUUM") || set_barrier(statement) {
            self.transaction_barriers.push(first.span.start);
        }
    }

    pub(in crate::migration) fn has_barrier_between(&self, start: Location, end: Location) -> bool {
        let at = self
            .transaction_barriers
            .partition_point(|&position| position < start);
        self.transaction_barriers
            .get(at)
            .is_some_and(|&position| position <= end)
    }
}

fn set_barrier(statement: &[&TokenWithSpan]) -> bool {
    let [set, kind, rest @ ..] = statement else {
        return false;
    };
    word(set, "SET")
        && (word(kind, "CONSTRAINTS")
            || word(kind, "XML")
            || ((word(kind, "LOCAL") || word(kind, "SESSION"))
                && rest.first().is_some_and(|option| word(option, "XML"))))
}
