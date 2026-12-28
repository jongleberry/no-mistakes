use super::super::super::{CheckFileFacts, PlaywrightModuleResolution};
use super::bindings::Binding;
use super::Value;
use crate::codebase::ts_source::FileIdMap;
use std::path::Path;

pub(super) fn resolve(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
    spec: &Path,
    local: &str,
    receiver: bool,
) -> Option<Value> {
    let mut path = spec.to_path_buf();
    let mut name = local.to_owned();
    let mut exported = false;
    let mut called = false;
    let mut seen = std::collections::HashSet::new();
    while seen.insert((path.clone(), name.clone(), exported)) {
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
                Binding::Factory(factory) => {
                    let i = import(factory)?;
                    if i.specifier == "msw/node" && i.imported == "setupServer" {
                        return Some(Value::Other);
                    }
                    if !receiver {
                        return None;
                    }
                    called = true;
                    name.clone_from(factory);
                    continue;
                }
                Binding::Local(alias) => {
                    name.clone_from(alias);
                    continue;
                }
            }
        };
        if matches!(module.as_str(), "@playwright/test" | "playwright/test") {
            return (next == "test").then_some(Value::Test);
        }
        path = resolver.support_path(module, &path)?;
        name.clone_from(next);
        exported = true;
    }
    None
}
