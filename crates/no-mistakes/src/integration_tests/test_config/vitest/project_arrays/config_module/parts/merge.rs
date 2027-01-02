use super::{merge_arguments, Config, Ctx, Scope};
use anyhow::Result;
use oxc_ast::ast::CallExpression;

#[derive(Clone, Copy)]
pub(in super::super) enum Expansion {
    Local,
    RootOnly,
    Merged,
}

/// Resolve the winning scalar before expanding any lists. Nested merges and
/// imported arguments inherit the outer pass, so each list expands only once.
pub(in super::super) fn read_merge(
    call: &CallExpression<'_>,
    direct: bool,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    let Some(base) = ctx
        .project_base
        .clone()
        .filter(|_| matches!(scope.projects, Expansion::Local))
    else {
        return merge_arguments(call, direct, scope, ctx);
    };
    let roots = Scope {
        projects: Expansion::RootOnly,
        ..scope
    };
    let merged = merge_arguments(call, direct, roots, ctx)?;
    if let Some(root) = merged.options.root {
        ctx.project_base = Some(base.join(root).into());
    }
    let projects = Scope {
        projects: Expansion::Merged,
        ..scope
    };
    let result = merge_arguments(call, direct, projects, ctx);
    ctx.project_base = Some(base);
    result
}

use crate::integration_tests::test_config::vitest::options::combined_vitest_aliases;

impl Config {
    /// Vite merges nested objects, joins arrays, and lets the later scalar win.
    pub(super) fn merge(&mut self, next: Self) {
        self.read |= next.read;
        let partial = next.partial;
        self.partial |= partial;
        self.gap = self.gap.or(next.gap);
        self.projects.explicit |= next.projects.explicit;
        self.projects.options.extend(next.projects.options);
        let base = &mut self.options;
        let next = next.options;
        base.plugins_declared |= next.plugins_declared;
        base.storybook = crate::integration_tests::test_config::vitest::storybook::join(
            base.storybook.take(),
            next.storybook,
        );
        base.unread_storybook = next.unread_storybook.or(base.unread_storybook.take());
        base.conditions = std::mem::take(&mut base.conditions).merged(next.conditions);
        base.aliases = combined_vitest_aliases(next.aliases, std::mem::take(&mut base.aliases));
        base.test_aliases =
            combined_vitest_aliases(next.test_aliases, std::mem::take(&mut base.test_aliases));
        base.alias_site = next.alias_site.or(base.alias_site.take());
        base.test_alias_site = next.test_alias_site.or(base.test_alias_site.take());
        base.suites = std::mem::take(&mut base.suites).merged(next.suites);
        base.deadlines.overlay(next.deadlines);
        base.concurrent = next.concurrent.or(base.concurrent);
        base.name = next.name.or(base.name.take());
        // Vite merges the two keys independently. Vitest reads test.root first.
        if (next.root.is_some() || next.unread_root)
            && (base.shadowed_root.is_none()
                || next.shadowed_root.is_some()
                || partial
                || next.hidden_root)
        {
            // A part that only can set `root` leaves the earlier one as the guess.
            if next.root.is_some() || !(partial || next.hidden_root) {
                base.root = next.root;
                base.shadowed_root = next.shadowed_root;
            }
            base.unread_root = next.unread_root;
        }
        base.discovery_dir = next.discovery_dir.or(base.discovery_dir.take());
        base.include = joined(base.include.take(), next.include);
        base.include_gap.merge(next.include_gap);
        base.exclude = joined(base.exclude.take(), next.exclude);
        base.unread_exclude |= next.unread_exclude;
        base.alias_sources.extend(next.alias_sources);
        base.test_alias_sources.extend(next.test_alias_sources);
        base.include_sources.extend(next.include_sources);
        base.exclude_sources.extend(next.exclude_sources);
        base.modules.extend(next.modules);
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
        base.hidden_root |= next.hidden_root;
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
