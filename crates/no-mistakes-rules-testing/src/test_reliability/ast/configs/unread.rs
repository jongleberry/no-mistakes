use super::super::{bindings::Bindings, Collector, Shape};
use super::combinations::Configs;
use super::layers::{Config, Layer, Source};
use crate::test_reliability::SettingsImport;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_span::{GetSpan, Span};

/// A part of a config that this file does not show.
#[derive(Clone, Copy)]
pub(super) struct Unread<'ast> {
    pub(super) span: Span,
    /// None when no value stands there, as in a file without an export.
    value: Option<&'ast Expression<'ast>>,
}

impl<'ast> Unread<'ast> {
    pub(super) fn at(span: Span) -> Self {
        Self { span, value: None }
    }

    /// The import that the value comes from: `base`, `base.test` or `create()`.
    fn import(&self, bindings: &Bindings<'_, 'ast>) -> Option<SettingsImport> {
        let mut value = unwrap_ts_wrappers(self.value?);
        let called = matches!(value, Expression::CallExpression(_));
        if let Expression::CallExpression(call) = value {
            value = unwrap_ts_wrappers(&call.callee);
        } else {
            while let Expression::StaticMemberExpression(member) = value {
                value = unwrap_ts_wrappers(&member.object);
            }
        }
        let Expression::Identifier(identifier) = value else {
            return None;
        };
        let import = bindings.import_origin(bindings.symbol(identifier)?, None)?;
        Some(SettingsImport {
            import,
            called,
            module: None,
        })
    }
}

impl<'ast> Configs<'ast> {
    pub(super) fn unread(value: &'ast Expression<'ast>) -> Self {
        Self::unread_part(Unread {
            span: value.span(),
            value: Some(value),
        })
    }

    pub(super) fn unread_part(unread: Unread<'ast>) -> Self {
        Self::layer(Layer {
            source: Source::Unread(unread),
            object: unread.span.start,
            certain: true,
        })
    }
}

impl<'ast> Collector<'_, 'ast> {
    /// Records each part of `config` that may set `name` out of sight.
    pub(super) fn record_unread(
        &mut self,
        target: &'static str,
        config: &Config<'ast>,
        name: &str,
        project: Option<&str>,
    ) {
        for unread in config.unread(name) {
            let mut location = self.location(Shape::UnreadRetry(target), unread.span, project);
            location.settings_import = unread.import(&self.bindings);
            self.locations.push(location);
        }
    }
}
