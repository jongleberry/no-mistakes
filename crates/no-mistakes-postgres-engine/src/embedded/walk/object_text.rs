//! The `text` of a query object, `const request = { text, values }`, is followed as
//! if it were a variable named `request.text`. An object query is then read by the
//! same code as the text passed plainly.

use super::resolve::classify_init;
use super::{BindingState, ScopeVisitor};
use crate::embedded::{unproven::text_of, EmbeddedSqlKind};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{AssignmentTarget, BindingPattern, Expression, VariableDeclarator};
use oxc_span::GetSpan;

mod query;

impl ScopeVisitor<'_> {
    fn scope_of(&self, name: &str) -> Option<usize> {
        self.scopes
            .iter()
            .rposition(|scope| scope.contains_key(name))
    }

    /// The variable that stands for the `text` of the object that `expression` names.
    fn object_text(&self, expression: &Expression<'_>) -> Option<String> {
        let Expression::Identifier(id) = unwrap_ts_wrappers(expression) else {
            return None;
        };
        let name = format!("{}.text", id.name);
        let scope = self.scope_of(&name)?;
        (self.scope_of(id.name.as_str()) == Some(scope)).then_some(name)
    }

    /// The variable that `target` writes, also one that stands for a `text`.
    pub(super) fn assigned_name(&self, target: &AssignmentTarget<'_>) -> Option<String> {
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(id) => Some(id.name.to_string()),
            AssignmentTarget::StaticMemberExpression(member) if member.property.name == "text" => {
                self.object_text(&member.object)
            }
            _ => None,
        }
    }

    /// `reached` is false when the scope is entered, before the declaration runs.
    pub(super) fn bind_object_text(&mut self, declaration: &VariableDeclarator<'_>, reached: bool) {
        let (BindingPattern::BindingIdentifier(id), Some(Expression::ObjectExpression(object))) = (
            &declaration.id,
            declaration.init.as_ref().map(unwrap_ts_wrappers),
        ) else {
            return;
        };
        let (Some(text), false) = (text_of(object), self.head_calls_only) else {
            return;
        };
        let name = format!("{}.text", id.name);
        let start = text.span().start;
        let line = byte_offset_to_line(self.source, start as usize);
        let binding = match unwrap_ts_wrappers(text) {
            // The value the variable has here. Later changes do not reach the object.
            Expression::Identifier(source) => self.captured(source.name.as_str(), line),
            _ => {
                let (sql, kind) = classify_init(text, true, self);
                let sql_source_positions = super::resolve::compose::expression_source_positions(
                    text,
                    self,
                    start as usize,
                    line,
                    sql.as_deref(),
                );
                let (variants, variants_limit) = if reached {
                    crate::embedded::forms_limit::capture(|| self.recover_variants(text))
                } else {
                    (None, false)
                };
                BindingState {
                    condition_key: Some(self.declaration_choice_key(text, start)),
                    variants,
                    variants_limit,
                    sql,
                    kind,
                    sql_source_positions,
                    ..unknown(line)
                }
            }
        };
        let Some(scope) = self.scope_of(id.name.as_str()) else {
            return;
        };
        let sql = binding.sql.clone();
        self.scopes[scope].insert(name.clone(), binding);
        self.clear_builder_fragment(scope, &name);
        self.note_builder_init(scope, &name, text, sql.as_deref(), line);
        self.note_text_start(scope, &name, text);
    }

    fn captured(&self, source: &str, line: u32) -> BindingState {
        let Some(mut binding) = self.lookup(source) else {
            return unknown(line);
        };
        // Another function can run before or after the variable changes.
        if binding.kind != EmbeddedSqlKind::ImmutableLocal && self.append_crosses_function(source) {
            binding.variants = None;
            binding.variants_limit = false;
        }
        BindingState {
            output: None,
            value_identity: None,
            executor_alias: None,
            builder_identity: None,
            ..binding
        }
    }
}

fn unknown(line: u32) -> BindingState {
    BindingState {
        output: None,
        value_identity: None,
        builder_identity: None,
        builder_effect_revision: 0,
        condition_key: None,
        variants: None,
        variants_limit: false,
        sql: None,
        kind: EmbeddedSqlKind::Dynamic,
        line,
        executor_alias: None,
        initialized: true,
        sql_builder: false,
        sql_source_positions: Vec::new(),
    }
}
