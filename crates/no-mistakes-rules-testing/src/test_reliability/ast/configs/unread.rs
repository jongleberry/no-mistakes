use super::super::{Collector, Shape};
use super::choices::Choice;
use super::combinations::Configs;
use super::condition::ChoicesFeasibility;
use super::layers::{Config, Layer, Source};
use crate::test_reliability::{playwright_provenance::ImportRef, Position, SettingsImport};
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, IdentifierReference, ModuleExportName, StringLiteral};
use oxc_span::{GetSpan, Span};

/// What stands at an unread part.
#[derive(Clone, Copy)]
pub(super) enum Place<'ast> {
    Nothing,
    /// Its effects are already represented by the invalidation layers.
    Write,
    Value(&'ast Expression<'ast>),
    /// `base` in `export { base as default }`.
    Name(&'ast IdentifierReference<'ast>),
    /// `export { default } from "./base"`: the module and the name in it.
    Module(&'ast StringLiteral<'ast>, &'ast ModuleExportName<'ast>),
}

/// A part of a config that this file does not show.
#[derive(Clone, Copy)]
pub(super) struct Unread<'ast> {
    pub(super) span: Span,
    pub(super) position: Position,
    pub(super) may_be_overridden: bool,
    pub(super) place: Place<'ast>,
}

impl<'ast> Unread<'ast> {
    pub(super) fn new(span: Span, place: Place<'ast>) -> Self {
        Self {
            span,
            position: Position::Config,
            may_be_overridden: false,
            place,
        }
    }

    pub(super) fn at(span: Span) -> Self {
        Self::new(span, Place::Nothing)
    }
}

impl<'ast> Configs<'ast> {
    pub(in super::super) fn unread(value: &'ast Expression<'ast>) -> Self {
        Self::unread_part(Unread::new(value.span(), Place::Value(value)))
    }

    pub(super) fn unread_part(unread: Unread<'ast>) -> Self {
        Self::layer(Layer {
            source: Source::Unread(unread),
            object: unread.span.start,
            certain: true,
        })
    }

    /// These configurations as something that stands at `position`.
    pub(super) fn standing(mut self, position: Position) -> Self {
        for layer in self.0.iter_mut().flat_map(|config| &mut config.layers) {
            if let Source::Unread(unread) = &mut layer.source {
                unread.position = position;
            }
        }
        self
    }

    /// These configurations after a change at `span` that unconditionally
    /// overwrites or deletes each property in `invalidated`, conditionally
    /// overwrites each `(property, choice)` in `guarded`, and may set
    /// anything else.
    pub(super) fn changed(
        mut self,
        span: Span,
        invalidated: &[&'ast str],
        guarded: &[(&'ast str, Choice<'ast>)],
    ) -> Self {
        for config in &mut self.0 {
            let object = config
                .layers
                .last()
                .map_or(span.start, |layer| layer.object);
            let mut seen = rustc_hash::FxHashSet::default();
            for &property in invalidated {
                if seen.insert(property) {
                    config.layers.push(Layer {
                        source: Source::Invalidates(property),
                        object,
                        certain: true,
                    });
                }
            }
            for &(property, choice) in guarded {
                if !seen.contains(property) {
                    config.layers.push(Layer {
                        source: Source::GuardedInvalidates(property, choice),
                        object,
                        certain: true,
                    });
                }
            }
            config.layers.push(Layer {
                source: Source::Unread(Unread::new(span, Place::Write)),
                object,
                certain: true,
            });
        }
        self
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
        if matches!(
            self.choices_feasibility(&config.choices),
            ChoicesFeasibility::Impossible
        ) {
            return;
        }
        for unread in config.unread(self, name) {
            let shape = Shape::UnreadRetry(target, unread.position);
            let mut location = self.location(shape, unread.span, project);
            location.settings_import = self.settings_import(unread);
            self.locations.push(location);
        }
    }

    /// The import that the value comes from: `base`, `base.test`, `create()`
    /// or `require("./base")`. None when this file changes the import, because
    /// its module does not show the change.
    fn settings_import(&self, unread: Unread<'ast>) -> Option<SettingsImport> {
        let mut called = false;
        let origin = match unread.place {
            Place::Nothing | Place::Write => return None,
            Place::Module(module, name) => {
                return Some(SettingsImport {
                    import: ImportRef::new(&js_literal(module), &module_export_name(name)),
                    called,
                    argument: None,
                    may_be_overridden: unread.may_be_overridden,
                    members: Vec::new(),
                    module: None,
                });
            }
            Place::Name(name)
                if if unread.position == Position::Projects {
                    self.bindings
                        .symbol(name)
                        .is_some_and(|s| self.is_imported_list_changed(s))
                } else {
                    self.is_changed(name)
                } =>
            {
                return None;
            }
            Place::Value(value)
                if if unread.position == Position::Projects {
                    self.reads_imported_list_changed(value)
                } else {
                    self.reads_changed(value)
                } =>
            {
                return None;
            }
            Place::Name(name) => self.trace_name(name, Vec::new())?,
            Place::Value(value) => match unwrap_ts_wrappers(value) {
                Expression::CallExpression(call) if self.origin(value).is_none() => {
                    called = true;
                    self.origin(&call.callee)?
                }
                value => self.origin(value)?,
            },
        };
        // A method of an import is not what the module exports.
        if origin.namespace || (called && origin.names.len() > 1) {
            return None;
        }
        let name = origin.names.first().map_or("default", String::as_str);
        let members = origin.names.iter().skip(1).cloned().collect();
        Some(SettingsImport {
            import: ImportRef::new(&origin.module, name),
            called,
            argument: None,
            may_be_overridden: unread.may_be_overridden,
            members,
            module: None,
        })
    }
}
