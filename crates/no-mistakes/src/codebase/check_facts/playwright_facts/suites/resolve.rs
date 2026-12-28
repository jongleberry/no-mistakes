use super::{
    Binding, CheckFileFacts, FileIdMap, Path, PlaywrightModuleResolution, SuiteOptions, Value,
};

pub(super) fn resolve(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
    spec: &Path,
    local: &str,
) -> Option<Value> {
    let mut budget = 256;
    follow(files, resolver, spec, local, &mut budget)
}

// Each merge branches into more module walks. Bound total work even for
// cyclic barrels and repeated diamonds in fixture definitions.
fn follow(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
    spec: &Path,
    local: &str,
    budget: &mut usize,
) -> Option<Value> {
    let mut options = SuiteOptions::Inherit;
    let mut path = spec.to_path_buf();
    let mut name = local.to_owned();
    let mut exported = false;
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
            let binding = ts.exported_bindings.iter().find(|b| b.exported == name)?;
            let Some(module) = &binding.specifier else {
                name.clone_from(&binding.local);
                exported = false;
                continue;
            };
            (module, &binding.local)
        } else if let Some(i) = import(&name) {
            (&i.specifier, &i.imported)
        } else {
            match file.visits.as_ref()?.bindings.get(&name)? {
                Binding::Written(options) => return Some(Value::Written(options.clone())),
                Binding::Function(options) => return Some(Value::Function(options.clone())),
                Binding::Object(overrides) => {
                    return Some(if *overrides {
                        Value::Override
                    } else {
                        Value::Other
                    })
                }
                Binding::Extended(parent, layer) => {
                    options = inherit(options, layer.clone());
                    name.clone_from(parent);
                    continue;
                }
                Binding::Factory(factory, args) => {
                    let i = import(factory)?;
                    if matches!(i.specifier.as_str(), "@playwright/test" | "playwright/test")
                        && i.imported == "mergeTests"
                    {
                        let args = args.as_ref()?;
                        if args.is_empty() {
                            return None;
                        }
                        for arg in args.iter().rev() {
                            let Value::Test(layer) = follow(files, resolver, &path, arg, budget)?
                            else {
                                return None;
                            };
                            options = inherit(options, layer);
                        }
                        return Some(Value::Test(options));
                    }
                    return (i.specifier == "msw/node" && i.imported == "setupServer")
                        .then_some(Value::Other);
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

// Walk from the newest layer toward the root. A newer base wins, but
// it cannot establish the origin of a page supplied by another fixture.
pub(super) fn inherit(newer: SuiteOptions, older: SuiteOptions) -> SuiteOptions {
    use SuiteOptions::{Base, Inherit, Replace};
    match (newer, older) {
        (Inherit, layer) | (layer, Inherit) => layer,
        (base @ Base(_), Base(_)) => base,
        _ => Replace,
    }
}
