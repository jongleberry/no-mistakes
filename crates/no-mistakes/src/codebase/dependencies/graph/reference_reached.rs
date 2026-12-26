include!("reference_proof.rs");
include!("reference_gaps.rs");
include!("reference_beyond.rs");
include!("reference_declarers.rs");

/// `(package, module)` pairs a written import already reaches.
fn reached_modules<'a>(facts: &'a LangFactMap, file: &'a LangFileFacts) -> Vec<(&'a str, &'a str)> {
    let mut modules = Vec::new();
    for path in file.resolved_imports.iter().chain(&file.named_imports) {
        let Some(reached) = facts.files.get(path) else {
            continue;
        };
        if let (Some(package), Some(module)) =
            (reached.package.as_deref(), reached.module.as_deref())
        {
            modules.push((package, module));
        }
    }
    modules
}

/// Written modules, plus this package's own modules that an import names.
/// Stores each module's stem once so repeated checks do not rescan paths.
fn module_pins<'a>(
    facts: &'a LangFactMap,
    file: &'a LangFileFacts,
) -> Vec<(&'a str, &'a str, Option<&'a str>)> {
    let mut pins: Vec<_> = reached_modules(facts, file)
        .into_iter()
        .map(|(owner, module)| (owner, module, reference_stem(module)))
        .collect();
    let Some(package) = file.package.as_deref() else {
        return pins;
    };
    for import in file.imports.iter().chain(&file.path_modules) {
        let Some(paths) = facts.files_by_module.get(import.as_str()) else {
            continue;
        };
        let own = paths.iter().any(|path| {
            facts
                .files
                .get(path)
                .and_then(|other| other.package.as_deref())
                == Some(package)
        });
        if own {
            pins.push((package, import.as_str(), reference_stem(import)));
        }
    }
    pins
}

/// Same pins as `module_pins`, using a prebuilt `(package, module)` set.
fn module_pins_indexed<'a>(
    pkg_modules: &crate::fx::FxHashSet<(&'a str, &'a str)>,
    file: &'a LangFileFacts,
    reached: &[(&'a str, &'a str)],
) -> Vec<(&'a str, &'a str, Option<&'a str>)> {
    let mut pins: Vec<_> = reached
        .iter()
        .map(|&(owner, module)| (owner, module, reference_stem(module)))
        .collect();
    if let Some(package) = file.package.as_deref() {
        for import in file.imports.iter().chain(&file.path_modules) {
            if pkg_modules.contains(&(package, import.as_str())) {
                pins.push((package, import.as_str(), reference_stem(import)));
            }
        }
    }
    pins
}

fn module_reached(reached: &[(&str, &str)], target: &LangFileFacts) -> bool {
    let (Some(package), Some(module)) = (target.package.as_deref(), target.module.as_deref())
    else {
        return false;
    };
    reached
        .iter()
        .any(|(owner, parent)| *owner == package && *parent == module)
}

/// The module name is already a written import's, or this package's, elsewhere.
fn module_pinned_elsewhere(
    pins: &[(&str, &str, Option<&str>)],
    target: &LangFileFacts,
    stem: Option<&str>,
) -> bool {
    let (Some(package), Some(module)) = (target.package.as_deref(), target.module.as_deref())
    else {
        return false;
    };
    pins.iter()
        .any(|(owner, parent, parent_stem)| *owner != package && (*parent == module || *parent_stem == stem))
}
