use super::super::{function_returns, root_spreads};
use super::{calls, objects, read, Ctx, Options, ProjectList, Scope, Want};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::{deadlines, vitest::Extends};
use crate::integration_tests::types::DeadlineUnknownReason;
use anyhow::Result;
use oxc_ast::ast::{CallExpression, Expression, ObjectExpression};
use oxc_span::{GetSpan, Span};

/// What could be read of one config, and where the first unread part is.
pub(in crate::integration_tests::test_config::vitest::project_arrays) struct Config {
    pub(in crate::integration_tests::test_config::vitest::project_arrays) options: Options,
    pub(in crate::integration_tests::test_config::vitest::project_arrays) projects: ProjectList,
    /// At least one object of the config was read.
    pub(in crate::integration_tests::test_config::vitest::project_arrays) read: bool,
    /// A whole part, such as an argument of `mergeConfig`, was not read.
    pub(in crate::integration_tests::test_config::vitest::project_arrays) partial: bool,
    /// Source offset of the first part whose projects are not proven.
    pub(in crate::integration_tests::test_config::vitest::project_arrays) gap: Option<u32>,
    /// A call returned the config, so no single object of the source holds it.
    pub(super) called: bool,
    /// `defineConfig(() => ({ ... }))`, which rules judge like a plain object.
    pub(super) plain_callback: bool,
}

impl Config {
    pub(super) fn unread(span: Span) -> Self {
        let mut config = Self::from_object(Options::default(), ProjectList::default(), span.start);
        config.read = false;
        config.mark_partial(span.start);
        config
    }

    pub(super) fn from_object(options: Options, projects: ProjectList, offset: u32) -> Self {
        let entries = &projects.options;
        // Projects replace the root's own fields, except where one inherits them.
        let own_fields = !projects.explicit
            || entries.is_empty()
            || entries
                .iter()
                .any(|entry| entry.extends == Some(Extends::True));
        let own_patterns = !projects.explicit || entries.is_empty();
        let incomplete = options.incomplete_projects
            || (options.hidden_fields && own_fields)
            || (options.misses_tests() && own_patterns)
            || entries.iter().any(|entry| {
                function_returns::is_incomplete(entry) || options.passes_unread_to(entry)
            });
        Self {
            options,
            projects,
            read: true,
            partial: false,
            gap: incomplete.then_some(offset),
            called: false,
            plain_callback: false,
        }
    }

    pub(super) fn marked_as_called(mut self) -> Self {
        self.called = true;
        self
    }

    pub(super) fn mark_incomplete(&mut self, offset: u32) {
        self.options.incomplete_projects = true;
        self.gap.get_or_insert(offset);
    }

    /// Vite joins lists, so a part that was not read can add `include` patterns.
    pub(super) fn mark_partial(&mut self, offset: u32) {
        self.mark_incomplete(offset);
        self.partial = true;
        self.options.unread_include = true;
        self.options.proven_only = true;
    }

    /// Whether an unread spread in this part can hold an `include` of its own.
    fn hides_patterns(&self) -> bool {
        let options = &self.options;
        self.gap.is_some()
            && options.hidden_fields
            && (options.include.is_none() || options.replaced_fields)
    }

    /// Vite merges nested objects, joins arrays, and lets the later scalar win.
    fn merge(&mut self, next: Self) {
        self.read |= next.read;
        self.partial |= next.partial;
        self.gap = self.gap.or(next.gap);
        self.projects.explicit |= next.projects.explicit;
        self.projects.options.extend(next.projects.options);
        let base = &mut self.options;
        let next = next.options;
        base.deadlines.overlay(next.deadlines);
        base.concurrent = next.concurrent.or(base.concurrent);
        base.name = next.name.or(base.name.take());
        if next.root.is_some() || next.unread_root {
            base.root = next.root;
            base.unread_root = next.unread_root;
        }
        base.include = joined(base.include.take(), next.include);
        base.unread_include |= next.unread_include;
        base.exclude = joined(base.exclude.take(), next.exclude);
        base.setup_files = joined(base.setup_files.take(), next.setup_files);
        base.global_setup = joined(base.global_setup.take(), next.global_setup);
        base.setup_files_cleared = base.setup_files.as_ref().is_some_and(Vec::is_empty);
        base.global_setup_cleared = base.global_setup.as_ref().is_some_and(Vec::is_empty);
        base.extends = next.extends.or(base.extends.take());
        base.deadline_extends = next.deadline_extends.or(base.deadline_extends.take());
        base.nested_test_scope |= next.nested_test_scope;
        base.incomplete_projects |= next.incomplete_projects;
        base.proven_only |= next.proven_only;
        base.hidden_fields |= next.hidden_fields;
        base.replaced_fields |= next.replaced_fields;
    }
}

fn joined<T>(base: Option<Vec<T>>, next: Option<Vec<T>>) -> Option<Vec<T>> {
    match (base, next) {
        (Some(mut base), Some(next)) => {
            base.extend(next);
            Some(base)
        }
        (base, next) => base.or(next),
    }
}

pub(super) fn read_object(
    object: &ObjectExpression<'_>,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    let offset = function_returns::project_offset(object);
    let unread = || Ok(Config::unread(Span::new(offset, offset)));
    let parsed = objects::project_options(object, ctx)
        .and_then(|options| Ok((options, root_spreads::project_options(object, ctx)?)));
    let (options, projects) = match parsed {
        Err(_) if scope.lenient => return unread(),
        parsed => parsed?,
    };
    let projects = projects.unwrap_or_default();
    let mut parts = std::iter::once(&options).chain(&projects.options);
    if scope.lenient && parts.any(|part| part.replaced_fields) {
        return unread();
    }
    let mut config = Config::from_object(options, projects, offset);
    if scope.unstable.changes(object, ctx) {
        config.mark_incomplete(offset);
    }
    Ok(config)
}

pub(super) fn read_merge(
    call: &CallExpression<'_>,
    direct: bool,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    // The public call takes two configs and an optional literal `isRoot`. Other
    // shapes keep every argument, without proof of the declared deadlines.
    let proved = direct && calls::is_public_merge(&call.arguments);
    let count = if proved { 2 } else { call.arguments.len() };
    let mut merged: Option<Config> = None;
    // Later arguments are read leniently: what cannot be read marks the config
    // incomplete instead of failing the run, and the other parts still apply.
    let mut scope = scope;
    for argument in call.arguments.iter().take(count) {
        let mut next = match argument.as_expression() {
            Some(value) => read(value, Want::Object, scope, ctx)?,
            None => Config::unread(argument.span()),
        };
        next.options.unread_include |= next.hides_patterns();
        match &mut merged {
            Some(base) => base.merge(next),
            None => merged = Some(next),
        }
        scope.lenient = true;
    }
    let mut config = merged.unwrap_or_else(|| Config::unread(call.span));
    if !proved || config.partial {
        obscure_deadlines(&mut config.options, call.span, ctx);
    }
    Ok(config)
}

pub(super) fn is_boolean(value: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(value), Expression::BooleanLiteral(_))
}

pub(super) fn obscure_deadlines(options: &mut Options, span: Span, ctx: &Ctx<'_, '_>) {
    let reason = DeadlineUnknownReason::UnsupportedConfigCall;
    deadlines::obscure(&mut options.deadlines, ctx.path, span, reason, true);
}
