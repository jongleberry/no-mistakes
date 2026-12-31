use super::{Extends, Options};
use crate::integration_tests::types::VitestSetupDependency;
use no_mistakes_testing_engine::vitest_project_merge::RuntimeAliases;
use std::{collections::BTreeMap, path::PathBuf};
pub(super) fn projects(root: &Options, entries: Vec<Options>, modern: bool) -> Vec<Options> {
    entries
        .into_iter()
        .map(|project| {
            if project.standalone_config {
                project
            } else {
                merge_options(root, project, modern)
            }
        })
        .collect()
}

pub(super) fn merge_options(root: &Options, mut project: Options, modern: bool) -> Options {
    if modern && project.extends.is_none() {
        project.extends = Some(Extends::True);
    }
    let mut deadlines = project.deadlines.clone();
    if project.deadline_extends.is_none()
        || matches!(project.deadline_extends.as_ref(), Some(Extends::True))
    {
        let path = root
            .deadlines
            .case
            .as_ref()
            .or(root.deadlines.hook.as_ref())
            .map(|declaration| declaration.path.clone())
            .unwrap_or_default();
        deadlines.inherit_missing(
            &root.deadlines,
            crate::integration_tests::types::DeadlineInheritance {
                path,
                project: project.name.clone(),
            },
        );
    }
    let concurrent = project
        .concurrent
        .or(match project.deadline_extends.as_ref() {
            Some(Extends::False) => None,
            Some(Extends::Unknown { .. }) => Some(true),
            _ => root.concurrent,
        });
    let moves_with_config = project.moves_with_config();
    let inherit = |local, parent: &RuntimeAliases| match project.extends {
        Some(Extends::True) => super::options::combined_aliases(local, parent.clone()),
        Some(Extends::Unknown { .. }) => RuntimeAliases::Unknown,
        _ => local,
    };
    // The project may use root dependencies even when the condition is unreadable.
    let may_inherit = matches!(
        project.extends,
        Some(Extends::True | Extends::Unknown { .. })
    );
    let mut modules = if may_inherit {
        root.modules.clone()
    } else {
        Default::default()
    };
    modules.extend(project.modules);
    use super::project_arrays::{WorkersPluginInputs, WorkersPoolInputs};
    let inherit_pool = may_inherit
        .then(|| root.workers_pool_inputs.clone())
        .flatten();
    let inherit_plugins = may_inherit
        .then(|| root.workers_plugin_inputs.clone())
        .flatten();
    let workers_pool_inputs =
        WorkersPoolInputs::merge_over(inherit_pool, project.workers_pool_inputs);
    let workers_plugin_inputs =
        WorkersPluginInputs::combine(inherit_plugins, project.workers_plugin_inputs);
    let workers_pool = project
        .workers_pool
        .or_else(|| may_inherit.then_some(root.workers_pool).flatten());
    Options {
        plugins_declared: project.plugins_declared || (may_inherit && root.plugins_declared),
        unread_storybook: project
            .unread_storybook
            .or_else(|| root.unread_storybook.clone().filter(|_| may_inherit)),
        storybook: project.storybook.or_else(|| {
            if may_inherit {
                root.storybook.clone()
            } else {
                None
            }
        }),
        modules,
        workers_pool,
        workers_pool_inputs,
        workers_plugin_inputs,
        conditions: if may_inherit {
            let mut conditions = root.conditions.clone().merged(project.conditions);
            conditions.unknown |= matches!(project.extends, Some(Extends::Unknown { .. }));
            conditions
        } else {
            project.conditions
        },
        test_aliases: inherit(project.test_aliases, &root.test_aliases),
        aliases: inherit(project.aliases, &root.aliases),
        hidden_fields: root.hidden_fields || project.hidden_fields,
        hidden_root: project.hidden_root,
        moved_root: root.can_hide_root() && moves_with_config,
        replaced_fields: root.replaced_fields || project.replaced_fields,
        include_gap: project
            .include_gap
            .inherit(root.include_gap, project.include.is_none()),
        proven_only: project.proven_only || (root.proven_only && !project.standalone_config),
        unread_exclude: project.unread_exclude || root.unread_exclude,
        alias_sources: Vec::new(),
        test_alias_sources: Vec::new(),
        include_sources: Vec::new(),
        exclude_sources: Vec::new(),
        unread_root: project.unread_root || (root.unread_root && moves_with_config),
        enabled: project.enabled.or(root.enabled),
        suites: root
            .suites
            .clone()
            .merged_project(project.suites, may_inherit),
        concurrent,
        deadlines,
        name: project.name.or_else(|| root.name.clone()),
        discovery_dir: project.discovery_dir.or_else(|| match project.extends {
            Some(Extends::True) => root.discovery_dir.clone(),
            Some(Extends::Unknown { .. }) if root.discovery_dir.is_some() => Some(Err(())),
            _ => None,
        }),
        shadowed_root: project.shadowed_root,
        root: match project.root {
            None if !project.unread_root => root.root.clone(),
            own => own,
        },
        include: project.include.or_else(|| root.include.clone()),
        exclude: combine_excludes(root.exclude.clone(), project.exclude),
        setup_files: if project.setup_files_cleared {
            project.setup_files
        } else {
            inherit_setup_files(
                may_inherit.then(|| root.setup_files.clone()).flatten(),
                project.setup_files,
            )
        },
        global_setup: if project.global_setup_cleared {
            project.global_setup
        } else {
            inherit_setup_files(
                may_inherit.then(|| root.global_setup.clone()).flatten(),
                project.global_setup,
            )
        },
        setup_files_cleared: project.setup_files_cleared,
        global_setup_cleared: project.global_setup_cleared,
        extends: project.extends,
        deadline_extends: project.deadline_extends,
        nested_test_scope: project.nested_test_scope,
        standalone_config: project.standalone_config,
        standalone_config_path: project.standalone_config_path,
        config_base: project.config_base.or_else(|| root.config_base.clone()),
        unresolved_entry: project.unresolved_entry,
        incomplete_projects: project.incomplete_projects || root.incomplete_projects,
    }
}

pub(super) fn inherit_setup_files(
    inherited: Option<Vec<VitestSetupDependency>>,
    local: Option<Vec<VitestSetupDependency>>,
) -> Option<Vec<VitestSetupDependency>> {
    match local {
        // Vitest treats an explicit empty list as an override, not absence.
        Some(setups) if setups.is_empty() => None,
        Some(local) => Some(inherited.into_iter().flatten().chain(local).collect()),
        None => inherited,
    }
}

pub(super) fn dedupe_resolved_setups(setups: &mut Vec<VitestSetupDependency>) {
    let mut retained = Vec::<VitestSetupDependency>::new();
    let mut resolved_indices = BTreeMap::<PathBuf, usize>::new();
    for setup in setups.drain(..) {
        let Some(identity) = setup.resolved_path.clone() else {
            retained.push(setup);
            continue;
        };
        if let Some(index) = resolved_indices.get(&identity).copied() {
            let existing = &mut retained[index];
            existing.trigger_paths.extend(setup.trigger_paths);
            existing
                .resolver_candidate_paths
                .extend(setup.resolver_candidate_paths);
            existing
                .transitive_trigger_paths
                .extend(setup.transitive_trigger_paths);
        } else {
            resolved_indices.insert(identity, retained.len());
            retained.push(setup);
        }
    }
    *setups = retained;
}

pub(super) fn combine_excludes(
    left: Option<Vec<String>>,
    right: Option<Vec<String>>,
) -> Option<Vec<String>> {
    combine_lists(left, right)
}

include!("merge/patterns.rs");
