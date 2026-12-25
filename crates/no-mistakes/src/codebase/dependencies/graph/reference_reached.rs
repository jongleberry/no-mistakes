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
fn module_pins<'a>(facts: &'a LangFactMap, file: &'a LangFileFacts) -> Vec<(&'a str, &'a str)> {
    let mut pins = reached_modules(facts, file);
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
            pins.push((package, import.as_str()));
        }
    }
    pins
}

/// A child module of a written import is where an `impl` in another file lives.
fn module_reached(reached: &[(&str, &str)], target: &LangFileFacts) -> bool {
    let (Some(package), Some(module)) = (target.package.as_deref(), target.module.as_deref())
    else {
        return false;
    };
    reached.iter().any(|(owner, parent)| {
        *owner == package
            && (*parent == module
                || module
                    .strip_prefix(*parent)
                    .is_some_and(|rest| rest.starts_with('.')))
    })
}

/// The module name is already the file's own, or a written import's, in another package.
fn module_pinned_elsewhere(pins: &[(&str, &str)], target: &LangFileFacts) -> bool {
    let (Some(package), Some(module)) = (target.package.as_deref(), target.module.as_deref())
    else {
        return false;
    };
    let stem = reference_stem(module);
    pins.iter().any(|(owner, parent)| {
        *owner != package && (*parent == module || reference_stem(parent) == stem)
    })
}
