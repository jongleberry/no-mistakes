use super::{LangFactMap, Names};
#[path = "python_django_apps.rs"]
mod apps;
use ruff_python_ast::Expr;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) const CALL_COMMAND: &str = "django.core.management.call_command";

#[derive(Default)]
pub(super) struct Django {
    pub(super) configs: BTreeMap<String, String>,
    apps: Option<AppList>,
    pub(super) candidates: BTreeSet<(String, Option<String>)>,
    pub(super) configured: bool,
    pub(super) runner: bool,
    pub(super) runs_tests: bool,
}

#[derive(Default)]
pub(super) struct Calls {
    commands: BTreeSet<String>,
    unknown_command: bool,
}

impl Calls {
    pub(super) fn record_command(&mut self, name: Option<String>) {
        if let Some(name) = name {
            self.commands.insert(name);
        } else {
            self.unknown_command = true;
        }
    }
}

impl Django {
    pub(super) fn launcher(&self) -> bool {
        self.configured && self.runner && self.runs_tests
    }
}

type Owners = BTreeMap<String, Option<PathBuf>>;

pub(super) fn link(
    facts: &mut LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &super::names::Modules,
    sources: &super::SourceStore,
    unknown_users: &mut BTreeSet<PathBuf>,
) {
    let calls = super::names::command_calls(facts, names, modules);
    let mut fallback = BTreeSet::new();
    let mut unread = BTreeSet::new();
    let mut literals = BTreeMap::<_, BTreeSet<_>>::new();
    let mut unknown_packages = BTreeSet::new();
    for (path, scope) in &calls {
        if !scope.commands.is_empty() {
            if let Some(package) = &facts.files[path].package {
                literals
                    .entry(package)
                    .or_default()
                    .extend(scope.commands.iter().map(String::as_str));
            }
        }
        if scope.unknown_command {
            unknown_packages.extend(facts.files[path].package.as_ref());
        }
    }
    for (path, scope) in names {
        if scope.django.launcher() {
            fallback.insert(path.clone());
        }
        if matches!(scope.django.apps, Some(AppList::Unknown))
            && facts.files[path].package.as_ref().is_some_and(|package| {
                literals.contains_key(package) || unknown_packages.contains(package)
            })
        {
            unread.insert(path.clone());
            unknown_users.insert(path.clone());
        }
    }
    sources.record_unread_apps(unread);
    if unknown_packages.is_empty() && literals.is_empty() {
        sources.record_django_fallbacks(fallback);
        return;
    }
    // The planner already follows reverse imports to files with unknown users.
    // Launchers, in contrast, trigger fallback only on a direct change.
    let owners = command_owners(facts, names, &unknown_packages, &literals, unknown_users);
    sources.record_django_fallbacks(fallback);
    for (path, scope) in &calls {
        if scope.commands.is_empty() {
            continue;
        }
        let Some(file) = facts.files.get_mut(path) else {
            continue;
        };
        let Some(commands) = file.package.as_ref().and_then(|p| owners.get(p)) else {
            continue;
        };
        file.resolved_imports.extend(
            scope
                .commands
                .iter()
                .flat_map(|name| {
                    commands
                        .iter()
                        .filter_map(move |list| list.get(name)?.as_ref())
                })
                .filter(|target| *target != path)
                .cloned(),
        );
        file.resolved_imports.sort();
        file.resolved_imports.dedup();
    }
}

fn command_owners(
    facts: &LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    unknown_packages: &BTreeSet<&String>,
    literals: &BTreeMap<&String, BTreeSet<&str>>,
    fallback: &mut BTreeSet<PathBuf>,
) -> BTreeMap<String, Vec<Owners>> {
    // A duplicate within one settings list is ambiguous. Distinct settings
    // can each identify a unique owner, so retain each list's result.
    let mut settings = BTreeMap::new();
    let mut unread = BTreeSet::new();
    for (path, scope) in names {
        let (Some(entries), Some(package)) = (&scope.django.apps, &facts.files[path].package)
        else {
            continue;
        };
        match entries {
            AppList::Known(entries) => {
                let installed = apps::resolve(facts, names, package, entries);
                settings
                    .entry(package)
                    .or_insert_with(Vec::new)
                    .push((installed, Owners::new()));
            }
            AppList::Unknown => {
                unread.insert(package);
            }
        }
    }
    for (path, file) in &facts.files {
        let (Some((app, command)), Some(package)) = (command_path(path), &file.package) else {
            continue;
        };
        let computed = unknown_packages.contains(package);
        if unread.contains(package) || !settings.contains_key(package) {
            if computed
                || (unread.contains(package)
                    && literals
                        .get(package)
                        .is_some_and(|calls| calls.contains(command)))
            {
                fallback.insert(path.clone());
            }
            continue;
        }
        for (apps, owners) in settings.get_mut(package).into_iter().flatten() {
            let known = apps.dirs.contains(app);
            if computed && (known || apps.unknown) {
                fallback.insert(path.clone());
            }
            if known {
                owners
                    .entry(command.to_owned())
                    .and_modify(|owner| *owner = None)
                    .or_insert_with(|| Some(path.clone()));
            }
        }
    }
    settings
        .into_iter()
        .map(|(package, lists)| {
            (
                package.clone(),
                lists.into_iter().map(|(_, owners)| owners).collect(),
            )
        })
        .collect()
}

fn command_path(path: &std::path::Path) -> Option<(&std::path::Path, &str)> {
    let dir = path
        .parent()
        .filter(|p| p.ends_with("management/commands"))?;
    let name = path.file_stem()?.to_str()?;
    (!name.starts_with('_')).then_some((dir.parent()?.parent()?, name))
}

include!("python_django_lists.rs");
