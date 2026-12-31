use super::{LangFactMap, Names};
use no_mistakes_invocation::RepoPath;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Django {
    pub(super) apps: Option<BTreeSet<String>>,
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
) {
    // A literal edge cannot account for other callers with computed names.
    // Keep uncertainty out of the import graph and local to command changes.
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
    let owners = command_owners(facts, names, &unknown_packages, &mut fallback);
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
    let mut owners = BTreeMap::<String, Owners>::new();
    for (path, file) in &facts.files {
        let Some((app, command)) = command_path(path) else {
            continue;
        };
        let Some(package) = &file.package else {
            continue;
        };
        let unknown = unknown_packages.contains(package);
        let Some(Some(apps)) = settings
            .get(&file.package)
            .filter(|apps| apps.is_some_and(|a| !a.is_empty()))
        else {
            if unknown {
                fallback.insert(path.clone());
            }
            continue;
        };
        let installed = facts
            .import_roots
            .get(package)
            .into_iter()
            .flatten()
            .any(|root| {
                RepoPath::from_os_path(root, app)
                    .is_ok_and(|rel| apps.contains(&rel.as_str().replace('/', ".")))
            });
        if installed {
            if unknown {
                fallback.insert(path.clone());
            }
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

impl Django {
    pub(super) fn record_apps(&mut self, value: &ruff_python_ast::Expr) {
        use ruff_python_ast::Expr;
        let values = match value {
            Expr::List(list) => list.elts.as_slice(),
            Expr::Tuple(tuple) => tuple.elts.as_slice(),
            _ => &[],
        };
        let apps = values
            .iter()
            .map(|item| {
                let Expr::StringLiteral(app) = item else {
                    return None;
                };
                Some(app.value.to_str().to_owned())
            })
            .collect::<Option<BTreeSet<_>>>()
            .unwrap_or_default();
        self.apps = Some(if self.apps.as_ref().is_none_or(|prev| prev == &apps) {
            apps
        } else {
            BTreeSet::new()
        });
    }
}
