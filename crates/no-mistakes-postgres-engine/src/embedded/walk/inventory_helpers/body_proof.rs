//! Which values are known to be another executor than the followed one.
//!
//! In `{ ...options, query: value }` the value replaces the transaction only when
//! it cannot have been made from it. `getExecutor(options)`, `tx.savepoint()` or a
//! parameter for which the caller passes `wrap(tx)` can all be the same
//! transaction, and then the lock behind the call is still one of it.

use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::body_spread::Later;
use super::opened::property;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;

/// What a property of an options object holds.
#[derive(Clone)]
pub(super) enum Held {
    Executor(TrackedBinding),
    /// An options object built before, whose `query` is this executor.
    Holder(TrackedBinding),
    /// Known to be no transaction that the walk follows.
    Another,
    Unread,
}

impl TrackedBinding {
    /// The same executor, handed on by `value`.
    pub(super) fn passed_by(mut self, value: &Expression<'_>) -> Self {
        let span = unwrap_ts_wrappers(value).span();
        self.gap.get_or_insert((span.start, span.end));
        self
    }
}

impl Held {
    pub(super) fn executor(&self) -> Option<&TrackedBinding> {
        match self {
            Self::Executor(binding) => Some(binding),
            Self::Holder(_) | Self::Another | Self::Unread => None,
        }
    }

    /// The executor held directly or one level further down.
    pub(super) fn any_executor(&self) -> Option<&TrackedBinding> {
        match self {
            Self::Executor(binding) | Self::Holder(binding) => Some(binding),
            Self::Another | Self::Unread => None,
        }
    }
}

impl<'a> BodyWalker<'a, '_> {
    pub(super) fn held(&self, value: &Expression<'a>) -> Held {
        if let Some(binding) = resolve_tracked_expr(self, value) {
            return Held::Executor(binding);
        }
        let another = match unwrap_ts_wrappers(value) {
            Expression::NullLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_) => true,
            Expression::Identifier(id) => match self.lookup_binding(id.name.as_str()) {
                Some(ScopeBinding::Parameter) => !self.ctx.derived.contains(id.name.as_str()),
                Some(_) => false,
                None => {
                    id.name == "undefined" || self.ctx.executor_bindings.contains(id.name.as_str())
                }
            },
            _ => false,
        };
        if another {
            Held::Another
        } else {
            Held::Unread
        }
    }

    /// `...undefined` and `...null` set no property. A local `undefined` can.
    pub(super) fn nothing(&self, value: &Expression<'a>) -> bool {
        match value {
            Expression::NullLiteral(_) => true,
            Expression::Identifier(id) => {
                id.name == "undefined" && self.lookup_binding("undefined").is_none()
            }
            _ => false,
        }
    }

    /// What `held` does to an executor that the same key held before it.
    pub(super) fn replaces(&self, held: &Held) -> Later {
        let replaces = match held {
            Held::Another => true,
            // In the function that opens it, a transaction is reported for itself.
            // A helper only has the parameter, and its caller may pass anything.
            Held::Executor(binding) => {
                !self.ctx.opened.is_empty()
                    && property(&binding.origin).is_none_or(|name| name == "query")
            }
            Held::Holder(_) | Held::Unread => false,
        };
        if replaces {
            Later::Replaces
        } else {
            Later::Unread
        }
    }

    /// Mark the parameters just bound that existed before any transaction in
    /// scope was opened. Such a value cannot have been made from one.
    pub(super) fn mark_parameters(&mut self) {
        let followed = |binding: &ScopeBinding| match binding {
            ScopeBinding::Tracked(_) => true,
            ScopeBinding::Options(built) => built.all_executors().next().is_some(),
            _ => false,
        };
        if self.ctx.opened.is_empty() || self.scopes.iter().flat_map(|s| s.values()).any(followed) {
            return;
        }
        for binding in self
            .scopes
            .last_mut()
            .into_iter()
            .flat_map(|s| s.values_mut())
        {
            *binding = ScopeBinding::Parameter;
        }
    }

    pub(super) fn is_arguments_read(&self, expr: &Expression<'_>) -> bool {
        matches!(unwrap_ts_wrappers(expr), Expression::Identifier(id) if id.name == "arguments")
            && self.nested_fn_depth == 0
            && !self
                .scopes
                .iter()
                .skip(self.own_scope_index)
                .any(|scope| scope.contains_key("arguments"))
    }

    pub(super) fn note_arguments_read(&mut self, name: &str) {
        if name == "arguments"
            && self.nested_fn_depth == 0
            && !self
                .scopes
                .iter()
                .skip(self.own_scope_index)
                .any(|scope| scope.contains_key("arguments"))
        {
            self.helper.reads_arguments = true;
        }
    }
}
