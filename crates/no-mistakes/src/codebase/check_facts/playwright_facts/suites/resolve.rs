use super::{
    Binding, CheckFileFacts, FileIdMap, Path, PlaywrightModuleResolution, SuiteOptions, Value,
};

mod stars;

pub(super) fn resolve(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
    spec: &Path,
    local: &str,
    receiver: bool,
) -> Option<Value> {
    let mut budget = 256;
    follow(files, resolver, spec, local, &mut budget, receiver)
}

// Each merge branches into more module walks. Bound total work even for
// cyclic barrels and repeated diamonds in fixture definitions.
fn follow(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
    spec: &Path,
    local: &str,
    budget: &mut usize,
    receiver: bool,
) -> Option<Value> {
    let mut options = SuiteOptions::Inherit;
    let mut path = spec.to_path_buf();
    let mut name = local.to_owned();
    let mut exported = false;
    let mut called = false;
    let mut seen = std::collections::HashSet::new();
    while seen.insert((path.clone(), name.clone(), exported)) {
        *budget = budget.checked_sub(1)?;
        let file = files.get(&path).filter(|f| f.parse_error.is_none())?;
        let ts = &file.ts;
        let import = |id: &str| {
            ts.imported_bindings
                .iter()
                .find(|i| !i.is_type_only && i.local == id)
        };
        let (module, next) = if exported {
            let Some(binding) = ts.exported_bindings.iter().find(|b| b.exported == name) else {
                match stars::target(files, resolver, &path, &name, budget)? {
                    stars::Target::Playwright => return Some(Value::Test(options)),
                    stars::Target::Module(target) => {
                        path = target;
                        continue;
                    }
                }
            };
            let Some(module) = &binding.specifier else {
                name.clone_from(&binding.local);
                exported = false;
                continue;
            };
            (module, &binding.local)
        } else if let Some(i) = import(&name) {
            if let Some(Binding::Object(value)) =
                file.visits.as_ref().and_then(|v| v.bindings.get(&name))
            {
                return (!called).then(|| Value::Object(value.clone()));
            }
            (&i.specifier, &i.imported)
        } else {
            match file.visits.as_ref()?.bindings.get(&name)? {
                // Only a proven test can establish a factory receiver.
                Binding::Function(_) | Binding::Object(_) | Binding::Override if called => {
                    return None
                }
                Binding::Object(options) => return Some(Value::Object(options.clone())),
                Binding::Function(options) => return Some(Value::Function(options.clone())),
                Binding::Override => return Some(Value::Override),
                Binding::Extended(parent, layer) => {
                    options = inherit(options, layer.clone());
                    name.clone_from(parent);
                    continue;
                }
                Binding::ExtendedMember(namespace, member, layer) => {
                    options = inherit(options, layer.clone());
                    let Some(i) = import(namespace) else {
                        return Some(Value::UnknownTest);
                    };
                    if i.kind
                        != crate::codebase::dependencies::extract::ImportedBindingKind::Namespace
                    {
                        return Some(Value::UnknownTest);
                    }
                    if matches!(i.specifier.as_str(), "@playwright/test" | "playwright/test") {
                        return (member == "test").then_some(Value::Test(options));
                    }
                    path = resolver.support_path(&i.specifier, &path)?;
                    name.clone_from(member);
                    exported = true;
                    continue;
                }
                Binding::Factory(factory, args) => {
                    let imported =
                        import(factory).map(|i| (i.specifier.as_str(), i.imported.as_str()));
                    if receiver
                        && imported.is_some_and(|(module, _)| {
                            !matches!(module, "msw/node" | "@playwright/test" | "playwright/test")
                        })
                    {
                        called = true;
                        name.clone_from(factory);
                        continue;
                    }
                    return factory_value(files, resolver, &path, imported, args, budget, options);
                }
                Binding::Local(alias) => {
                    name.clone_from(alias);
                    continue;
                }
            }
        };
        if matches!(module.as_str(), "@playwright/test" | "playwright/test") {
            return (next == "test").then_some(Value::Test(options));
        }
        path = resolver.support_path(module, &path)?;
        name.clone_from(next);
        exported = true;
    }
    None
}

fn factory_value(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
    path: &Path,
    imported: Option<(&str, &str)>,
    args: &Option<Vec<String>>,
    budget: &mut usize,
    options: SuiteOptions,
) -> Option<Value> {
    let Some((specifier, imported)) = imported else {
        return Some(Value::UnknownTest);
    };
    if matches!(specifier, "@playwright/test" | "playwright/test") && imported == "mergeTests" {
        let Some(args) = args.as_ref().filter(|args| !args.is_empty()) else {
            return Some(Value::UnknownTest);
        };
        return merged_options(files, resolver, path, args, budget, options);
    }
    (specifier == "msw/node" && imported == "setupServer").then_some(Value::Other)
}

fn merged_options(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
    path: &Path,
    args: &[String],
    budget: &mut usize,
    mut options: SuiteOptions,
) -> Option<Value> {
    for arg in args.iter().rev() {
        let layer = match follow(files, resolver, path, arg, budget, false) {
            Some(Value::Test(layer)) => layer,
            _ => return Some(Value::UnknownTest),
        };
        options = inherit(options, layer);
    }
    Some(Value::Test(options))
}

// Walk from the newest layer toward the root. A newer base wins, but
// it cannot establish the origin of a page supplied by another fixture.
// UnknownBase is uncertainty only about the base value, so a literal base can
// settle it without erasing page-ownership uncertainty.
pub(super) fn inherit(newer: SuiteOptions, older: SuiteOptions) -> SuiteOptions {
    use SuiteOptions::{Base, Inherit, Replace, UnknownBase};
    match (newer, older) {
        (Inherit, layer) | (layer, Inherit) => layer,
        (base @ (Base(_) | UnknownBase), Base(_) | UnknownBase) => base,
        _ => Replace,
    }
}
