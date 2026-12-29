use super::{record, Event};
use sqlparser::{
    ast::Statement,
    tokenizer::{Location, Span},
};
use std::iter::Peekable;

pub(in crate::migration) struct Barriers {
    pending: Peekable<std::vec::IntoIter<Span>>,
    active_end: Option<Location>,
}

impl Barriers {
    pub(in crate::migration) fn new(spans: Vec<Span>) -> Self {
        Self {
            pending: spans.into_iter().peekable(),
            active_end: None,
        }
    }

    pub(in crate::migration) fn record(
        &mut self,
        statement: &Statement,
        position: Location,
        ordinal: usize,
        facts: &mut crate::SqlSchemaFileFacts,
    ) {
        let out = &mut facts.definition_events;
        let mut first = None;
        while let Some(span) = self.pending.next_if(|span| span.start <= position) {
            self.active_end = Some(span.end);
            first.get_or_insert(span.start.line.max(1) as usize);
        }
        if let Some(line) = first {
            out.push(Event::OpaqueExecution {
                line,
                can_end_transaction: true,
            });
        }
        if self.active_end.is_none_or(|end| position >= end) {
            record(statement, position.line.max(1) as usize, ordinal, out);
            // One event per statement covers all implicit indexes it creates.
            if facts.indexes.last().is_some_and(|index| {
                index.source_order == ordinal && index.unique && index.name.is_none()
            }) {
                let name = match statement {
                    Statement::CreateTable(t) if !t.temporary => &t.name,
                    Statement::AlterTable(t) => &t.name,
                    _ => return,
                };
                if let Some(table) = super::qualified_name(name) {
                    out.push(Event::ConstraintIndex {
                        table,
                        qualified: name.0.len() == 2,
                        source_order: ordinal,
                    });
                }
            }
        }
    }

    pub(in crate::migration) fn finish(mut self, out: &mut Vec<Event>) {
        if let Some(span) = self.pending.next() {
            let line = span.start.line.max(1) as usize;
            out.push(Event::OpaqueExecution {
                line,
                can_end_transaction: true,
            });
        }
    }
}
