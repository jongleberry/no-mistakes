//! Joining goes on past an appended value that is not read. Rules that judge a
//! whole statement stop there instead, so only a query that tracks composed
//! builders gets a text with a gap in it.
use super::super::resolve::append::first_static_arg;
use super::super::resolve::compose::{
    builder_binding_recovered, contains_parameter_helper, resolve_chain_recovered, tag_shadowed,
};
use super::super::resolve::functions::provenance::RecoveredSql;
use super::super::variants::template::append::receiver;
use super::super::{BindingState, ScopeVisitor};
use super::ComposedBuilder;
use crate::embedded::tags::is_sql_tag;
use crate::embedded::{placeholders, EmbeddedSqlKind};
use no_mistakes_postgres_sql::template_relations::UNREAD_PART;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, VariableDeclarator};
use oxc_span::GetSpan;

/// Appended chains nested deeper than this are one gap.
pub(super) const MAX_DEPTH: u8 = 16;

impl ScopeVisitor<'_> {
    /// Join `name.append(..)` with a gap when its text is not read, or may not
    /// be there: in a branch, a loop or another function. `false` leaves the
    /// call to the join every rule uses.
    pub(in crate::embedded::walk) fn join_unread_append(
        &mut self,
        name: &str,
        call: &CallExpression<'_>,
    ) -> bool {
        if !self.executor_options.track_composed_builders {
            return false;
        }
        let maybe = self.append_may_not_run(name);
        if !maybe && first_static_arg(call, self).is_some() {
            return false;
        }
        let Some(mut text) = builder_binding_recovered(name, self) else {
            return false;
        };
        if maybe {
            self.join_in_block(name, call);
            text.append(self.unread(call.span.start));
        } else {
            text.append(self.appended(call, MAX_DEPTH));
        }
        self.hold(name, text);
        self.note_composed_builder(name);
        true
    }

    /// Let `const name = sql`..`.append(value)` hold its text with the gap.
    pub(in crate::embedded::walk) fn bind_unread_chain(
        &mut self,
        declarator: &VariableDeclarator<'_>,
    ) {
        let (BindingPattern::BindingIdentifier(name), Some(init)) =
            (&declarator.id, &declarator.init)
        else {
            return;
        };
        let name = name.name.as_str();
        if !self.executor_options.track_composed_builders
            || (self.binding(name)).is_none_or(|held| held.kind != EmbeddedSqlKind::Dynamic)
        {
            return;
        }
        if let Some(text) = self.chain_steps(init, MAX_DEPTH).pop() {
            self.hold(name, text);
        }
    }

    /// Keep the text of a chain, bound or not. One that starts from no template
    /// is only what its links add.
    pub(in crate::embedded::walk) fn note_unread_chain(&mut self, call: &CallExpression<'_>) {
        let start = call.span.start;
        // The links of one chain start where it does, and the last is met first.
        if !self.executor_options.track_composed_builders
            || (self.composed_builders.iter()).any(|builder| builder.chain == Some(start))
        {
            return;
        }
        let Some((base, links)) = links_of(call) else {
            return;
        };
        let steps = self.steps_from(base, &links, MAX_DEPTH);
        if steps.is_empty() {
            self.note_loose_links(base, &links);
        }
        self.composed_builders
            .extend(steps.into_iter().map(|text| ComposedBuilder {
                sql_text: placeholders::publish_placeholders(text.sql),
                line: text.line,
                positions: text.positions,
                chain: Some(start),
                partial: false,
            }));
    }

    fn hold(&mut self, name: &str, text: RecoveredSql) {
        let scope = (self.scopes.iter_mut().rev()).find_map(|scope| scope.get_mut(name));
        if let Some(binding) = scope {
            *binding = BindingState {
                sql: Some(text.sql),
                sql_source_positions: text.positions,
                line: text.line,
                kind: EmbeddedSqlKind::Composed,
                executor_alias: None,
                condition_key: None,
                variants: None,
                ..binding.clone()
            };
        }
    }

    fn chain_steps(&self, expression: &Expression<'_>, depth: u8) -> Vec<RecoveredSql> {
        match unwrap_ts_wrappers(expression) {
            Expression::CallExpression(call) => links_of(call)
                .map(|(base, links)| self.steps_from(base, &links, depth))
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// The text of a chain after each of its links. Empty when `base` is
    /// anything but a trusted template or a helper that returns one.
    fn steps_from(
        &self,
        base: &Expression<'_>,
        links: &[&CallExpression<'_>],
        depth: u8,
    ) -> Vec<RecoveredSql> {
        let trusted = match base {
            Expression::TaggedTemplateExpression(tagged) => is_sql_tag(
                &tagged.tag,
                &mut |name| tag_shadowed(name, self),
                self.functions.imported_sql_tags(),
            ),
            // A helper that returns its own parameter shares the caller's builder.
            Expression::CallExpression(_) => !contains_parameter_helper(base, self),
            _ => false,
        };
        let Some(mut text) = trusted
            .then(|| resolve_chain_recovered(base, self))
            .flatten()
        else {
            return Vec::new();
        };
        let mut steps = Vec::with_capacity(links.len());
        for link in links {
            text.append(self.appended(link, depth));
            steps.push(text.clone());
        }
        steps
    }

    pub(super) fn part(&self, argument: &Expression<'_>, depth: u8) -> RecoveredSql {
        resolve_chain_recovered(argument, self)
            .or_else(|| self.chain_steps(argument, depth.checked_sub(1)?).pop())
            .unwrap_or_else(|| self.unread(argument.span().start))
    }

    pub(super) fn unread(&self, start: u32) -> RecoveredSql {
        RecoveredSql {
            sql: UNREAD_PART.to_string(),
            line: byte_offset_to_line(self.source, start as usize),
            positions: Vec::new(),
            origins: vec![0; UNREAD_PART.len()],
            invocations: Default::default(),
        }
    }
}

/// What a chain starts from, and its `.append` calls, the first one first.
pub(in crate::embedded::walk) fn links_of<'a>(
    call: &'a CallExpression<'a>,
) -> Option<(&'a Expression<'a>, Vec<&'a CallExpression<'a>>)> {
    let mut links = Vec::new();
    let mut current = call;
    loop {
        let object = receiver(current)?;
        links.push(current);
        match unwrap_ts_wrappers(object) {
            Expression::CallExpression(inner) if receiver(inner).is_some() => current = inner,
            base => {
                links.reverse();
                return Some((base, links));
            }
        }
    }
}
