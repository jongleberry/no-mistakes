use super::layers::{definitions, ResolvedLayer, TestResolution};
use super::{Binding, CheckFileFacts, FileIdMap, Path, PlaywrightModuleResolution, Value};

mod factory;
mod stars;
pub(super) mod writes;
use writes::Scope;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Lookup {
    Options,
    Export,
    Receiver,
    Registration,
}

// A factory can supply suite settings without proving which page a callback
// receives. Only a resolved mergeTests chain proves a factory registration.
fn direct_test(
    name: &str,
    lookup: Lookup,
    called: bool,
    outward: Vec<ResolvedLayer>,
) -> Option<Value> {
    if name != "test" || (called && lookup == Lookup::Registration) {
        return None;
    }
    Some(Value::Test(TestResolution::outward(outward)))
}

pub(super) fn resolve(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &Scope<'_>,
    spec: &Path,
    local: &str,
    lookup: Lookup,
) -> Option<Value> {
    let mut budget = 256;
    follow(files, resolver, spec, local, &mut budget, lookup)
}

pub(super) fn resolve_object(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &Scope<'_>,
    spec: &Path,
    local: &str,
    budget: &mut usize,
) -> Option<super::layers::ObjectBinding> {
    match follow(files, resolver, spec, local, budget, Lookup::Options)? {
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
    lookup: Lookup,
) -> Option<Value> {
    let mut outward = Vec::new();
    let mut path = spec.to_path_buf();
    let mut name = local.to_owned();
    let mut exported = lookup == Lookup::Export;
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
                match stars::target(files, resolver.modules, &path, &name, budget)? {
                    stars::Target::Playwright => {
                        return direct_test(&name, lookup, called, outward);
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
            if let Some(local) = file
                .visits
                .as_ref()
                .filter(|_| resolver.writes.is_some())
                .and_then(|v| match v.bindings.get(&name)? {
                    Binding::WrittenImport(entries) => entries.get(&None),
                    _ => None,
                })
            {
                if called {
                    return None;
                }
                // The declaration joins this writer with the initializer and
                // sibling writers. Keep local evidence for unresolved imports.
                let scope = Scope {
                    modules: resolver.modules,
                    writes: None,
                };
                let target = resolve_object(files, &scope, &path, &name, budget);
                return Some(resolver.written_object(local, target));
            }
            (&i.specifier, &i.imported)
        } else {
            match file.visits.as_ref()?.bindings.get(&name)? {
                // Only a proven test can establish a factory receiver.
                Binding::Function(_) | Binding::Object(_) | Binding::Override if called => {
                    return None
                }
                Binding::WrittenImport(_) => return None,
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
                    use crate::codebase::dependencies::extract::ImportedBindingKind;
                    let Some(i) =
                        import(namespace).filter(|i| i.kind == ImportedBindingKind::Namespace)
                    else {
                        return Some(Value::UnknownTest);
                    };
                    (&i.specifier, member)
                }
                Binding::Factory(factory, args) => {
                    let imported =
                        import(factory).map(|i| (i.specifier.as_str(), i.imported.as_str()));
                    if lookup != Lookup::Options && imported.is_some_and(can_follow_factory) {
                        called = true;
                        name.clone_from(factory);
                        continue;
                    }
                    return factory::value(files, resolver, &path, imported, args, budget, outward);
                }
            }
        };
        if matches!(module.as_str(), "@playwright/test" | "playwright/test") {
            return direct_test(next, lookup, called, outward);
        }
        path = resolver.modules.support_path(module, &path)?;
        name.clone_from(next);
        exported = true;
    }
    None
}

fn can_follow_factory((module, _): (&str, &str)) -> bool {
    !matches!(module, "msw/node" | "@playwright/test" | "playwright/test")
}
