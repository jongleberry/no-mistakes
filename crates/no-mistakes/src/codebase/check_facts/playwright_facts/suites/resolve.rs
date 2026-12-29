use super::layers::{append_merged, definitions, ResolvedLayer, TestResolution};
use super::{Binding, CheckFileFacts, FileIdMap, Path, PlaywrightModuleResolution, Value};

mod stars;
pub(super) mod writes;
use writes::Scope;

pub(super) fn resolve(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &Scope<'_>,
    spec: &Path,
    local: &str,
) -> Option<Value> {
    let mut budget = 256;
    follow(files, resolver, spec, local, &mut budget)
}

pub(super) fn resolve_object(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &Scope<'_>,
    spec: &Path,
    local: &str,
    budget: &mut usize,
) -> Option<super::layers::ObjectBinding> {
    match follow(files, resolver, spec, local, budget)? {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

// Each merge branches into more module walks. Bound total work even for
// cyclic barrels and repeated diamonds in fixture definitions.
fn follow(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &Scope<'_>,
    spec: &Path,
    local: &str,
    budget: &mut usize,
) -> Option<Value> {
    let mut outward = Vec::new();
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
            let Some(binding) = ts.exported_bindings.iter().find(|b| b.exported == name) else {
                match stars::target(files, resolver.modules, &path, &name, budget)? {
                    stars::Target::Playwright => {
                        return Some(Value::Test(TestResolution::outward(outward)));
                    }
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
            if let Some(Binding::Object(value)) = file
                .visits
                .as_ref()
                .filter(|_| resolver.writes.is_some())
                .and_then(|v| v.bindings.get(&name))
            {
                return Some(Value::Object(value.clone()));
            }
            (&i.specifier, &i.imported)
        } else {
            match file.visits.as_ref()?.bindings.get(&name)? {
                Binding::Object(object) => return Some(resolver.object(object)),
                Binding::Local(alias) => {
                    name.clone_from(alias);
                    continue;
                }
                _ if resolver.writes.is_none() => return None,
                Binding::Function(options) => return Some(Value::Function(options.clone())),
                Binding::Override => return Some(Value::Override),
                Binding::Extended(parent, layers) => {
                    outward.extend(
                        definitions(files, resolver, &path, layers, budget)
                            .into_iter()
                            .rev(),
                    );
                    name.clone_from(parent);
                    continue;
                }
                Binding::ExtendedMember(namespace, member, layers) => {
                    outward.extend(
                        definitions(files, resolver, &path, layers, budget)
                            .into_iter()
                            .rev(),
                    );
                    let Some(i) = import(namespace) else {
                        return Some(Value::UnknownTest);
                    };
                    if i.kind
                        != crate::codebase::dependencies::extract::ImportedBindingKind::Namespace
                    {
                        return Some(Value::UnknownTest);
                    }
                    if matches!(i.specifier.as_str(), "@playwright/test" | "playwright/test") {
                        return (member == "test")
                            .then_some(Value::Test(TestResolution::outward(outward)));
                    }
                    path = resolver.modules.support_path(&i.specifier, &path)?;
                    name.clone_from(member);
                    exported = true;
                    continue;
                }
                Binding::Factory(factory, args) => {
                    let imported =
                        import(factory).map(|i| (i.specifier.as_str(), i.imported.as_str()));
                    return factory_value(files, resolver, &path, imported, args, budget, outward);
                }
            }
        };
        if matches!(module.as_str(), "@playwright/test" | "playwright/test") {
            return (next == "test").then_some(Value::Test(TestResolution::outward(outward)));
        }
        path = resolver.modules.support_path(module, &path)?;
        name.clone_from(next);
        exported = true;
    }
    None
}

fn factory_value(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &Scope<'_>,
    path: &Path,
    imported: Option<(&str, &str)>,
    args: &Option<Vec<String>>,
    budget: &mut usize,
    outward: Vec<ResolvedLayer>,
) -> Option<Value> {
    let Some((specifier, imported)) = imported else {
        return Some(Value::UnknownTest);
    };
    if matches!(specifier, "@playwright/test" | "playwright/test") && imported == "mergeTests" {
        let Some(args) = args.as_ref().filter(|args| !args.is_empty()) else {
            return Some(Value::UnknownTest);
        };
        return merged_resolution(files, resolver, path, args, budget, outward);
    }
    (specifier == "msw/node" && imported == "setupServer").then_some(Value::Other)
}

fn merged_resolution(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &Scope<'_>,
    path: &Path,
    args: &[String],
    budget: &mut usize,
    outward: Vec<ResolvedLayer>,
) -> Option<Value> {
    let mut layers = Vec::new();
    for arg in args {
        let chain = match follow(files, resolver, path, arg, budget) {
            Some(Value::Test(chain)) => chain,
            _ => return Some(Value::UnknownTest),
        };
        append_merged(&mut layers, &chain.layers);
    }
    layers.extend(TestResolution::outward(outward).layers);
    Some(Value::Test(TestResolution::forward(layers)))
}
