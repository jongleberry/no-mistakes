//! Read a query whose whole text is written in an object, or in each arm of a choice.

use crate::embedded::{
    EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlKind, EmbeddedSqlSourcePosition,
    EmbeddedSqlVariant,
};

/// A text, with a marker for each value that is not known.
#[derive(Clone, Default)]
pub(super) struct Written {
    pub(super) text: String,
    /// The text has a marker.
    pub(super) partial: bool,
}

impl Written {
    pub(super) fn push(&mut self, piece: Option<Self>, index: usize) {
        self.partial |= piece.as_ref().is_none_or(|piece| piece.partial);
        match piece {
            Some(piece) => self.text.push_str(&piece.text),
            None => self.text.push_str(&format!("sql_placeholder_{index}")),
        }
    }
}

/// What is written about the start of one call's query.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownStart {
    /// The `text` of an object query: the start of the whole query.
    pub object: Option<String>,
    /// The written arms of a choice. Other arms may not be written here.
    pub arms: Vec<String>,
    /// Every text the query can be. Empty when a part of one is unknown.
    pub complete: Vec<String>,
}

impl KnownStart {
    /// `call` with its query read, when nothing of it was read and every text it
    /// can be is written. Each SQL line maps to the line of the call.
    pub fn read(&self, call: &EmbeddedSqlCall) -> Option<EmbeddedSqlCall> {
        if self.complete.is_empty() || call.sql_text.is_some() || !call.variants.is_empty() {
            return None;
        }
        let positions = |sql: &str| {
            (1..=sql.split('\n').count() as u32)
                .map(|sql_line| EmbeddedSqlSourcePosition {
                    sql_line,
                    sql_column: 1,
                    source_line: call.line,
                    source_path: None,
                })
                .collect::<Vec<_>>()
        };
        let mut read = call.clone();
        if let [sql] = self.complete.as_slice() {
            read.kind = EmbeddedSqlKind::Inline;
            read.sql_text = Some(sql.clone());
            read.sql_source_positions = positions(sql);
        } else {
            read.kind = EmbeddedSqlKind::Dynamic;
            for sql in &self.complete {
                let variant = EmbeddedSqlVariant {
                    sql_text: sql.clone(),
                    line: call.line,
                    sql_source_positions: positions(sql),
                    ..Default::default()
                };
                EmbeddedSqlVariant::push_unique(&mut read.variants, variant);
            }
        }
        Some(read)
    }
}

impl EmbeddedSqlFileFacts {
    /// The call at `index` with its query read off an object or a choice of them,
    /// when the walk did not read it.
    #[doc(hidden)]
    pub fn read_written_query(&self, index: usize) -> Option<EmbeddedSqlCall> {
        let start = self.object_starts.get(self.call_spans.get(index)?)?;
        start.read(self.calls.get(index)?)
    }
}
