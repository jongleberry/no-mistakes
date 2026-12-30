use crate::extract::FileFacts;

pub(super) enum Step {
    Follow(String, String),
    Origin { binding: String, export: String },
    Stars(Vec<String>),
    Done,
}

pub(super) fn decide(file: &FileFacts, export: &str, stable: bool) -> Step {
    use no_mistakes_ts_facts::ast::namespace_path::{through, SEPARATOR};
    if let Some((head, rest)) = export.split_once(SEPARATOR) {
        if let Some(source) = file.forwarding.namespace_exports.get(head) {
            return Step::Follow(source.clone(), rest.to_owned());
        }
        if let Some((_, local)) = file.reexports.iter().find(|(name, _)| name == head) {
            if !file.export_from.contains_key(head) {
                if let Some(source) = file.namespace_imports.get(local) {
                    return Step::Follow(source.clone(), rest.to_owned());
                }
            }
        }
        return match decide(file, head, stable) {
            Step::Follow(source, imported) => Step::Follow(source, through(&imported, rest)),
            Step::Stars(sources) => Step::Stars(sources),
            _ => Step::Done,
        };
    }
    if file.forwarding.namespace_exports.contains_key(export) {
        return Step::Done;
    }
    if file.exported_values.contains(export) {
        if has_local_definition(file, export, export) {
            return Step::Origin {
                binding: export.to_string(),
                export: export.to_string(),
            };
        }
        if let Some((_, bound)) = file
            .reexports
            .iter()
            .find(|(exported, _)| exported == export)
        {
            if let Some((specifier, imported)) = imported_binding(file, bound) {
                return Step::Follow(specifier.to_string(), imported.to_string());
            }
        }
        if let Some(local) = file.exported_initializers.get(export) {
            if !has_local_definition(file, local, export) {
                if let Some((specifier, imported)) = imported_binding(file, local) {
                    return Step::Follow(specifier.to_string(), imported.to_string());
                }
            }
        }
        return Step::Origin {
            binding: export.to_string(),
            export: export.to_string(),
        };
    }
    if let Some((specifier, imported)) = file.export_from.get(export) {
        return Step::Follow(specifier.clone(), imported.clone());
    }
    if let Some((_, local)) = file
        .reexports
        .iter()
        .find(|(exported, _)| exported == export)
    {
        return alias_step(file, local, export);
    }
    if export == "default" {
        return file
            .default_export_alias
            .as_deref()
            .map_or(Step::Done, |local| alias_step(file, local, export));
    }
    if stable && file.explicit_enqueue_exports.contains(export) {
        return Step::Done;
    }
    Step::Stars(file.star_exports.clone())
}

fn alias_step(file: &FileFacts, local: &str, exported: &str) -> Step {
    if has_local_definition(file, local, exported) {
        return Step::Origin {
            binding: local.to_string(),
            export: canonical_local_export(file, local, exported).to_string(),
        };
    }
    if let Some((specifier, imported)) = imported_binding(file, local) {
        return Step::Follow(specifier.to_string(), imported.to_string());
    }
    if let Some(target) = file.imported_queue_aliases.get(local) {
        if let Some((specifier, imported)) = imported_binding(file, target) {
            return Step::Follow(specifier.to_string(), imported.to_string());
        }
    }
    Step::Origin {
        binding: local.to_string(),
        export: canonical_local_export(file, local, exported).to_string(),
    }
}

fn has_local_definition(file: &FileFacts, local: &str, exported: &str) -> bool {
    file.queue_bindings.contains_key(local)
        || file.pending_queue_bindings.contains_key(local)
        || file.exported_strings.contains_key(exported)
        || file.stable_exported_strings.contains_key(exported)
        || file
            .exported_enqueue_properties
            .get(exported)
            .is_some_and(|props| !props.is_empty())
}

pub(crate) fn imported_binding<'a>(file: &'a FileFacts, local: &str) -> Option<(&'a str, &'a str)> {
    if let Some((specifier, imported)) = file.string_imports.get(local) {
        return Some((specifier.as_str(), imported.as_str()));
    }
    file.imports
        .iter()
        .find(|binding| binding.local == local)
        .map(|binding| (binding.source.as_str(), binding.imported.as_str()))
}

fn canonical_local_export<'a>(file: &'a FileFacts, local: &'a str, exported: &'a str) -> &'a str {
    if file.exported_values.contains(local) {
        return local;
    }
    if file
        .reexports
        .iter()
        .any(|(exp, loc)| exp == local && loc == local && !file.export_from.contains_key(exp))
    {
        return local;
    }
    file.reexports
        .iter()
        .filter(|(exp, loc)| loc == local && !file.export_from.contains_key(exp))
        .map(|(exp, _)| exp.as_str())
        .chain((file.default_export_alias.as_deref() == Some(local)).then_some("default"))
        .min()
        .unwrap_or(exported)
}
