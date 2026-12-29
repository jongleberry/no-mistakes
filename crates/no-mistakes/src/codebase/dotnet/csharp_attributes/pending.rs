use super::resolve::{self, candidates, is_test, simple_name};
use super::{declared, scenarios, Import};
use crate::codebase::dependencies::graph::dotnet_project_scope;
use crate::codebase::dotnet::types::FeatureProject;
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts, DotnetProjectFacts};
use crate::fx::FxHashSet;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// What a repository and a project add to the built-in test attribute names.
#[derive(Default)]
pub(in super::super) struct Recognized {
    declared: FxHashSet<String>,
    bindings: FxHashSet<String>,
}

// Returns whether this compilation finds a test or a step in the file, and
// whether it finds a step. Only ever clears the support flag, because a linked
// file is resolved once for each project that compiles it.
pub(in super::super) fn resolve_pending(
    file: &mut DotnetFileFacts,
    globals: &[Import],
    recognized: &Recognized,
) -> (bool, bool) {
    let facts = &file.attributes;
    let mut runnable = false;
    let mut stepped = false;
    for usage in &facts.non_methods {
        let targets = candidates(usage, &facts.local, globals);
        if let Some(reason) = resolve::shared_setup(&targets) {
            file.filter_blocker = Some(reason);
        }
    }
    for usage in &facts.methods {
        let targets = candidates(usage, &facts.local, globals);
        if let Some(reason) = resolve::shared_setup(&targets) {
            file.filter_blocker = Some(reason);
        }
        if targets
            .iter()
            .any(|target| is_test(target) || recognized.declared.contains(simple_name(target)))
        {
            runnable = true;
        }
        if scenarios::is_step(usage, &targets, &recognized.bindings) {
            runnable = true;
            stepped = true;
            file.filter_blocker = Some(scenarios::BLOCKER);
        }
        // A second class can use a custom test attribute. Once a file is
        // runnable, include every attributed method owner in its filter.
        if let Some(owner) = &usage.owner {
            file.test_classes.insert(owner.clone());
        } else {
            file.filter_blocker = Some("Unresolved C# test method owner");
        }
    }
    if runnable {
        mark_runnable(file);
    }
    (runnable, stepped)
}

fn mark_runnable(file: &mut DotnetFileFacts) {
    file.has_test_methods = true;
    file.is_support = false;
}

// Attributes from packages have no declaration to read, so judge their names.
// Only test projects do this: `[LoadTest]` elsewhere is not a test.
fn resolve_by_name(file: &mut DotnetFileFacts, globals: &[Import]) {
    let facts = &file.attributes;
    let named = facts.methods.iter().any(|usage| {
        candidates(usage, &facts.local, globals)
            .iter()
            .any(|target| resolve::name_suggests_test(target))
    });
    if named {
        mark_runnable(file);
    }
}

fn is_test_project(project: Option<&DotnetProjectFacts>) -> bool {
    project.is_some_and(|project| {
        project.is_test
            || project.package_references.iter().any(|package| {
                let package = package.to_ascii_lowercase();
                ["xunit", "nunit", "mstest", "reqnroll", "specflow"]
                    .iter()
                    .any(|prefix| package.starts_with(prefix))
                    || package == "microsoft.net.test.sdk"
                    || package == "tunit"
                    || package.starts_with("tunit.")
            })
    })
}

// The global imports of one compilation.
fn project_globals(
    facts: &DotnetFactMap,
    owner: Option<&DotnetProjectFacts>,
    paths: &BTreeSet<PathBuf>,
) -> Vec<Import> {
    let mut globals: Vec<_> = paths
        .iter()
        .filter_map(|path| facts.files.get(path))
        .flat_map(|file| {
            file.attributes
                .globals
                .iter()
                .filter_map(move |import| super::conditions::active(import, owner, &file.path))
        })
        .collect();
    if let Some(owner) = owner {
        globals.extend(owner.usings.iter().map(|target| Import {
            conditions: Vec::new(),
            speculative: false,
            alias: None,
            target: target.clone(),
        }));
    }
    globals
}

pub(in super::super) fn resolve_project_attributes(
    facts: &mut DotnetFactMap,
    all_files: &[PathBuf],
) {
    // Linked sources can run in any compiling project. Keep pending names
    // available for every membership.
    let memberships: BTreeMap<_, _> = facts.files_by_project.iter().collect();
    let globals: BTreeMap<_, _> = memberships
        .iter()
        .map(|(&project, &paths)| {
            let owner = facts.projects.get(project);
            (project, project_globals(facts, owner, paths))
        })
        .collect();
    let scopes: BTreeMap<_, _> = memberships
        .keys()
        .copied()
        .map(|project| (project, dotnet_project_scope(facts, project)))
        .collect();
    let mut declared = declared::test_attributes(facts, &globals, &scopes);
    let features = scenarios::feature_folders(all_files);
    for (&project, &paths) in &memberships {
        let owner = facts.projects.get(project);
        let globals = &globals[project];
        let bases: FxHashSet<_> = paths
            .iter()
            .filter_map(|path| facts.files.get(path))
            .flat_map(|file| file.attributes.possible_bases.iter().cloned())
            .collect();
        let scenario_files = owner.and_then(|owner| features.get(&owner.project_dir));
        let has_features = scenario_files.is_some();
        let recognized = Recognized {
            declared: declared.remove(project).unwrap_or_default(),
            bindings: if has_features {
                scenarios::binding_classes(facts, paths, globals)
            } else {
                Default::default()
            },
        };
        let mut test_project = is_test_project(owner);
        let mut own_steps = false;
        for path in paths {
            if let Some(file) = facts.files.get_mut(path) {
                let (runnable, stepped) = resolve_pending(file, globals, &recognized);
                test_project |= runnable;
                own_steps |= stepped;
                if file.test_classes.iter().any(|name| bases.contains(name)) {
                    file.filter_blocker
                        .get_or_insert("Inherited tests may run under another class");
                }
            }
        }
        if let Some(files) = scenario_files.filter(|_| test_project) {
            let files = files.clone();
            let found = FeatureProject { files, own_steps };
            facts.feature_projects.insert(project.clone(), found);
        }
        // Steps from a library leave the scenarios with no class to name here.
        let outside_steps = has_features && !own_steps;
        for path in paths {
            if let Some(file) = facts.files.get_mut(path) {
                if test_project {
                    resolve_by_name(file, globals);
                }
                if outside_steps && file.has_test_methods {
                    file.filter_blocker.get_or_insert(scenarios::BLOCKER);
                }
            }
        }
    }
}
