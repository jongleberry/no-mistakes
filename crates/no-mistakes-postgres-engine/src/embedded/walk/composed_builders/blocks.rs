//! What a builder holds where a block that may not run appends to it. The text
//! after the block has a gap there. This one is read as if the block ran once.
use super::super::resolve::compose::builder_binding_recovered;
use super::super::resolve::functions::provenance::RecoveredSql;
use super::super::ScopeVisitor;
use super::unread::MAX_DEPTH;
use super::ComposedBuilder;
use crate::embedded::{first_call_argument, placeholders};
use crate::fx::FxHashMap;
use oxc_ast::ast::{CallExpression, Expression, ForStatement};
use oxc_span::{GetSpan, Span};

/// The branches, loops and functions around the place that is walked.
#[derive(Default)]
pub(in crate::embedded::walk) struct Blocks {
    open: Vec<u32>,
    entered: u32,
    /// By the scope and name of the builder, the outermost block first.
    texts: FxHashMap<(usize, String), Vec<BlockText>>,
    /// The update of each `for (init; test; update)` around it.
    updates: Vec<Option<Span>>,
}

struct BlockText {
    block: u32,
    /// Where its first append starts in the source.
    start: u32,
    text: RecoveredSql,
}

impl Blocks {
    pub(in crate::embedded::walk) fn enter(&mut self) {
        self.entered += 1;
        self.open.push(self.entered);
    }

    pub(in crate::embedded::walk) fn leave(&mut self) {
        self.open.pop();
    }

    pub(in crate::embedded::walk) fn enter_for(&mut self, statement: &ForStatement<'_>) {
        self.updates
            .push(statement.update.as_ref().map(GetSpan::span));
    }

    pub(in crate::embedded::walk) fn leave_for(&mut self) {
        self.updates.pop();
    }

    /// An update is walked before the body of its loop, and runs after it.
    fn in_update(&self, call: &CallExpression<'_>) -> bool {
        (self.updates.iter().flatten()).any(|update| update.contains_inclusive(call.span))
    }
}

impl ScopeVisitor<'_> {
    /// Join `name.append(..)` to the text of the innermost block. The blocks
    /// around it get a gap, as the text after them does.
    pub(super) fn join_in_block(&mut self, name: &str, call: &CallExpression<'_>) {
        let (Some(key), Some(&block)) = (self.builder_key(name), self.blocks.open.last()) else {
            return;
        };
        let mut texts = self.blocks.texts.remove(&key).unwrap_or_default();
        texts.retain(|text| self.blocks.open.contains(&text.block));
        let start = call.span.start;
        if self.blocks.in_update(call) {
            for text in &mut texts {
                text.text.append(self.unread(start));
            }
            self.blocks.texts.insert(key, texts);
            return;
        }
        if texts.last().is_none_or(|text| text.block != block) {
            let around = texts.last().map(|around| around.text.clone());
            let Some(text) = around.or_else(|| builder_binding_recovered(name, self)) else {
                return;
            };
            texts.push(BlockText { block, start, text });
        }
        if let Some((inner, around)) = texts.split_last_mut() {
            inner.text.append(self.appended(call, MAX_DEPTH));
            for outer in around {
                outer.text.append(self.unread(start));
            }
            let text = inner.text.clone();
            self.composed_builders.push(partial(text, inner.start));
        }
        self.blocks.texts.insert(key, texts);
    }

    /// Keep what the links of `base.append(..).append(..)` add when nothing
    /// says what `base` holds, such as a parameter or a `let` builder.
    pub(super) fn note_loose_links(
        &mut self,
        base: &Expression<'_>,
        links: &[&CallExpression<'_>],
    ) {
        let joined = matches!(base, Expression::Identifier(name)
            if builder_binding_recovered(name.name.as_str(), self).is_some());
        let [first, rest @ ..] = links else {
            return;
        };
        if joined || rest.is_empty() {
            return;
        }
        let mut text = self.appended(first, MAX_DEPTH);
        for link in rest {
            text.append(self.appended(link, MAX_DEPTH));
            self.composed_builders
                .push(partial(text.clone(), first.span.start));
        }
    }

    pub(super) fn appended(&self, call: &CallExpression<'_>, depth: u8) -> RecoveredSql {
        match first_call_argument(call) {
            Some(argument) => self.part(argument, depth),
            None => self.unread(call.span.start),
        }
    }
}

fn partial(text: RecoveredSql, start: u32) -> ComposedBuilder {
    ComposedBuilder {
        sql_text: placeholders::publish_placeholders(text.sql),
        line: text.line,
        positions: text.positions,
        chain: Some(start),
        partial: true,
    }
}
