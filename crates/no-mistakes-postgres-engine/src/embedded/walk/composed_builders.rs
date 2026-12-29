//! The text each builder holds when its scope ends, for queries that read
//! SQL no executor receives.
use super::super::{placeholders, EmbeddedSqlKind, EmbeddedSqlSourcePosition};
use super::{BindingState, ScopeVisitor};

pub(super) mod blocks;
mod depth;
mod unread;
pub(super) use unread::links_of;

/// Text composed with `.append` or `+`, recovered by the same walk executor
/// calls use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposedBuilder {
    pub sql_text: String,
    /// The source line the text starts on.
    pub line: u32,
    pub positions: Vec<EmbeddedSqlSourcePosition>,
    /// Where the chain starts in the source, for one no binding holds.
    pub chain: Option<u32>,
    /// More may come before this text, or it may not be there at all.
    pub partial: bool,
}

impl ScopeVisitor<'_> {
    /// Keep what `name` holds now: a later escape, such as `return name`,
    /// forgets the text.
    pub(super) fn note_composed_builder(&mut self, name: &str) {
        if !self.executor_options.track_composed_builders {
            return;
        }
        let composed = self.binding(name).and_then(composed);
        self.composed_builders.extend(composed);
    }

    /// Every composed binding still held when its scope ends.
    pub(super) fn note_composed_builders(&mut self) {
        if !self.executor_options.track_composed_builders {
            return;
        }
        let Some(scope) = self.scopes.last() else {
            return;
        };
        let composed: Vec<_> = scope.values().filter_map(composed).collect();
        self.composed_builders.extend(composed);
    }
}

fn composed(binding: &BindingState) -> Option<ComposedBuilder> {
    (binding.kind == EmbeddedSqlKind::Composed).then_some(())?;
    Some(ComposedBuilder {
        sql_text: placeholders::publish_placeholders(binding.sql.clone()?),
        line: binding.line,
        positions: binding.sql_source_positions.clone(),
        chain: None,
        partial: false,
    })
}
