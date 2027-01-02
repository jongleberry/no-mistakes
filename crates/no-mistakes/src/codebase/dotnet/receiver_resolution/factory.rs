use super::type_name::{cached_file_scope, resolve_type_name};
use super::TypeResolution;
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};

pub(super) fn resolve(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
    owner: &str,
    method: &str,
    awaited: bool,
    arguments: &[String],
) -> TypeResolution {
    let scope = cached_file_scope(facts, source);
    let mut resolved = TypeResolution::default();
    let mut found = false;
    let key = (owner.to_string(), method.to_string(), awaited);
    for (path, result) in facts.factory_returns.get(&key).into_iter().flatten() {
        let Some(factory_file) = facts.files.get(path) else {
            continue;
        };
        if !factory_file
            .compilations(facts)
            .any(|project| scope.contains(project))
        {
            continue;
        }
        found = true;
        if let Some(result) = result {
            if result == "dynamic" {
                resolved.unknown = true;
                continue;
            }
            let step = resolve_type_name(facts, factory_file, result);
            resolved.identities.extend(step.identities);
            resolved.unknown |= step.unknown;
        } else {
            resolved.unknown |= arguments.is_empty();
            for argument in arguments {
                let step = resolve_type_name(facts, source, argument);
                resolved.identities.extend(step.identities);
                resolved.unknown |= step.unknown;
            }
        }
    }
    resolved.unknown |= !found;
    resolved
}
