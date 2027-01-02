use super::super::{DotnetFactMap, DotnetFileFacts};
use super::TypeResolution;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default)]
pub(crate) struct ProjectImports {
    pub(super) namespaces: BTreeSet<String>,
    aliases: BTreeMap<String, BTreeSet<String>>,
}

pub(super) fn in_scope<'a>(
    facts: &'a DotnetFactMap,
    source: &'a DotnetFileFacts,
) -> impl Iterator<Item = &'a ProjectImports> {
    source
        .compilations(facts)
        .filter_map(|p| facts.projects.get(p))
        .map(|project| {
            project.receiver_imports.get_or_init(|| {
                let mut imports = ProjectImports {
                    namespaces: project.usings.clone(),
                    ..Default::default()
                };
                for file in project
                    .compile_files
                    .difference(&project.speculative_files)
                    .filter_map(|path| facts.files.get(path))
                {
                    imports
                        .namespaces
                        .extend(file.global_usings.iter().cloned());
                    for (alias, target) in &file.visibility.global_aliases {
                        imports
                            .aliases
                            .entry(alias.clone())
                            .or_default()
                            .insert(target.clone());
                    }
                }
                imports
            })
        })
}

// A linked source can see different targets for one spelling. Resolve the
// alias targets directly, without following aliases in the caller again.
pub(super) fn resolve_alias(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
    name: &str,
) -> Option<TypeResolution> {
    let root = name.split('.').next()?;
    let mut result = None;
    for target in in_scope(facts, source)
        .filter_map(|imports| imports.aliases.get(root))
        .flatten()
    {
        let qualified = format!("{target}{}", &name[root.len()..]);
        let step = super::type_name::resolve_name(facts, source, &qualified, None);
        let resolved = result.get_or_insert_with(TypeResolution::default);
        resolved.identities.extend(step.identities);
        resolved.unknown |= step.unknown;
    }
    result
}
