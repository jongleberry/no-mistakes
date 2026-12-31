use super::{LangFactMap, Names};
#[path = "python_django_apps.rs"]
mod apps;
use ruff_python_ast::Expr;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Django {
    pub(super) configs: BTreeMap<String, String>,
    apps: Option<AppList>,
    pub(super) commands: BTreeSet<String>,
    pub(super) unknown_command: bool,
    pub(super) configured: bool,
    pub(super) runner: bool,
    pub(super) runs_tests: bool,
}

impl Django {
    pub(super) fn launcher(&self) -> bool {
        self.configured && self.runner && self.runs_tests
    }
}

type Owners = BTreeMap<String, Option<PathBuf>>;

// Resolve only commands belonging to a single installed app. A dynamic app
// list or conflicting settings in the same package leaves ownership unknown.
pub(super) fn link(
    facts: &mut LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    sources: &super::SourceStore,
    unknown_users: &mut BTreeSet<PathBuf>,
) {
    let mut fallback = BTreeSet::new();
    let mut unknown_packages = BTreeSet::new();
    for (path, scope) in names {
        if scope.django.launcher() {
            fallback.insert(path.clone());
        }
        if scope.django.unknown_command {
            unknown_packages.extend(facts.files[path].package.as_ref());
        }
    }
    if unknown_packages.is_empty() && names.values().all(|scope| scope.django.commands.is_empty()) {
        sources.record_django_fallbacks(fallback);
        return;
    }
    // The planner already follows reverse imports to files with unknown users.
    // Launchers, in contrast, trigger fallback only on a direct change.
    let owners = command_owners(facts, names, &unknown_packages, unknown_users);
    sources.record_django_fallbacks(fallback);
    for (path, scope) in names {
        if scope.django.commands.is_empty() {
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
                .django
                .commands
                .iter()
                .filter_map(|name| commands.get(name)?.clone())
                .filter(|target| target != path),
        );
        file.resolved_imports.sort();
        file.resolved_imports.dedup();
    }
}

fn command_owners(
    facts: &LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    unknown_packages: &BTreeSet<&String>,
    fallback: &mut BTreeSet<PathBuf>,
) -> BTreeMap<String, Owners> {
    let mut settings = BTreeMap::new();
    for (path, scope) in names {
        if let Some(apps) = &scope.django.apps {
            let package = &facts.files[path].package;
            let entry = settings.entry(package.clone()).or_insert(Some(apps));
            if *entry != Some(apps) {
                *entry = None;
            }
        }
    }
    let installed: BTreeMap<_, _> = settings
        .into_iter()
        .filter_map(|(package, entries)| {
            let package = package?;
            let AppList::Known(entries) = entries? else {
                return None;
            };
            let apps = apps::resolve(facts, names, &package, entries);
            Some((package, apps))
        })
        .collect();
    let mut owners = BTreeMap::<String, Owners>::new();
    for (path, file) in &facts.files {
        let Some((app, command)) = command_path(path) else {
            continue;
        };
        let Some(package) = &file.package else {
            continue;
        };
        let unknown = unknown_packages.contains(package);
        let apps = installed.get(package);
        let known = apps.is_some_and(|apps| apps.dirs.contains(app));
        if unknown && (known || apps.is_none_or(|apps| apps.unknown)) {
            fallback.insert(path.clone());
        }
        if known {
            owners
                .entry(package.clone())
                .or_default()
                .entry(command.to_owned())
                .and_modify(|owner| *owner = None)
                .or_insert_with(|| Some(path.clone()));
        }
    }
    owners
}

fn command_path(path: &std::path::Path) -> Option<(&std::path::Path, &str)> {
    let dir = path
        .parent()
        .filter(|p| p.ends_with("management/commands"))?;
    let name = path.file_stem()?.to_str()?;
    (!name.starts_with('_')).then_some((dir.parent()?.parent()?, name))
}

// A literal empty list can acquire owners later. An unreadable list cannot
// become complete just because a later addition is literal.
#[derive(PartialEq)]
enum AppList {
    Known(BTreeSet<String>),
    Unknown,
}

fn literal_apps(items: Option<&[Expr]>) -> AppList {
    let apps = items.and_then(|items| {
        items
            .iter()
            .map(|item| match item {
                Expr::StringLiteral(app) => Some(app.value.to_str().to_owned()),
                _ => None,
            })
            .collect()
    });
    apps.map_or(AppList::Unknown, AppList::Known)
}

impl Django {
    pub(super) fn record_apps(&mut self, value: &Expr) {
        let apps = literal_apps(app_items(value));
        self.apps = Some(if self.apps.as_ref().is_none_or(|prev| prev == &apps) {
            apps
        } else {
            AppList::Unknown
        });
    }

    pub(super) fn add_apps(&mut self, items: Option<&[Expr]>) {
        match (&mut self.apps, literal_apps(items)) {
            (Some(AppList::Known(apps)), AppList::Known(more)) => apps.extend(more),
            _ => self.apps = Some(AppList::Unknown),
        }
    }
}

pub(super) fn app_items(value: &Expr) -> Option<&[Expr]> {
    match value {
        Expr::List(list) => Some(&list.elts),
        Expr::Tuple(tuple) => Some(&tuple.elts),
        _ => None,
    }
}
