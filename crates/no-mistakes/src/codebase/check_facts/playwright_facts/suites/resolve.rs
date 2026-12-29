use super::layers::{definitions, ResolvedLayer, TestResolution};
use super::{Binding, CheckFileFacts, FileIdMap, Path, PlaywrightModuleResolution, Value};

mod factory;
mod stars;
pub(super) mod writes;
use std::ops::ControlFlow::{self, Break, Continue};
use writes::Scope;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Lookup<'a> {
    Options,
    Export,
    Receiver,
    Owner(Option<&'a str>),
    Registration,
}

// A factory can supply suite settings without proving which page a callback
// receives. Only a resolved mergeTests chain proves a factory registration.
fn direct_test(
    name: &str,
    lookup: Lookup<'_>,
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
    lookup: Lookup<'_>,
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
    lookup: Lookup<'_>,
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
        let import = |id: &str| value_import(file, id);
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
            if let Some(local) = resolver.local_write(file, &name) {
                return (!called).then(|| {
                    // Resolve without applying writes until we have the declaration.
                    let scope = Scope {
                        modules: resolver.modules,
                        writes: None,
                    };
                    let target = resolve_object(files, &scope, &path, &name, budget);
                    resolver.written_object(local, target)
                });
            }
            (&i.specifier, &i.imported)
        } else {
            match file.visits.as_ref()?.bindings.get(&name)? {
                Binding::Local(alias) => {
                    name.clone_from(alias);
                    continue;
                }
                Binding::Object(object) => return (!called).then(|| resolver.object(object)),
                _ if resolver.writes.is_none() => return None,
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
                    if factory::can_follow(lookup, imported) {
                        called = true;
                        name.clone_from(factory);
                        continue;
                    }
                    return factory::value(files, resolver, &path, imported, args, budget, outward);
                }
                binding => match resolve_leaf(binding, lookup, called) {
                    Break(value) => return value,
                    Continue(target) => {
                        name.clone_from(target);
                        continue;
                    }
                },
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

// Forwarded calls stay in the same walk so they share its cycle guard and budget.
fn resolve_leaf<'a>(
    binding: &'a Binding,
    lookup: Lookup<'_>,
    called: bool,
) -> ControlFlow<Option<Value>, &'a String> {
    match binding {
        Binding::Function { forwards, .. }
            if lookup == Lookup::Owner(None) && forwards.helper(called) =>
        {
            Break(Some(Value::Other))
        }
        _ if called => Break(None),
        Binding::Function { forwards, options } => match lookup {
            Lookup::Owner(hook) => forwards.target(hook).map_or(Break(None), Continue),
            _ => Break(Some(Value::Function(options.clone()))),
        },
        Binding::Override => Break(Some(Value::Override)),
        _ => Break(None),
    }
}

fn value_import<'a>(
    file: &'a CheckFileFacts,
    name: &str,
) -> Option<&'a no_mistakes_ts_facts::extract::ImportedBinding> {
    file.ts
        .imported_bindings
        .iter()
        .find(|i| !i.is_type_only && i.local == name)
}
