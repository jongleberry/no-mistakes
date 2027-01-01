use super::super::view::{Facts, View};
use crate::codebase::symbols::ImpactWarning;
use std::collections::BTreeMap;

use crate::codebase::dependencies::graph::dotnet_file_scope;
use crate::codebase::dotnet::DotnetFactMap;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub(super) fn inferred_callers(
    facts: &DotnetFactMap,
    declaration: &Path,
    symbol: &str,
) -> BTreeSet<PathBuf> {
    let mut callers = BTreeSet::new();
    let Some(target) = facts.files.get(declaration) else {
        return callers;
    };
    let Some(owners) = target.member_owners.get(symbol) else {
        return callers;
    };
    if !facts
        .symbol_declarations
        .get(symbol)
        .is_some_and(|paths| paths.contains(declaration))
    {
        return callers;
    }
    // A field can only supply a receiver in the same compilation and the
    // same namespace, enclosing type chain and generic arity.
    let mut generic = HashSet::new();
    let mut returns = HashSet::new();
    let mut fields = HashSet::new();
    for file in facts.files.values() {
        let Some(project) = &file.project else {
            continue;
        };
        for (owner, method, ty) in &file.visibility.static_returns {
            match ty {
                None => {
                    generic.insert((project, owner, method));
                }
                Some(ty) if owners.contains(ty) => {
                    returns.insert((project, owner, method));
                }
                _ => {}
            }
        }
        for (id, name, ty) in &file.visibility.fields {
            if owners.contains(ty) {
                fields.insert((project, &file.visibility.parts[id], name));
            }
        }
    }
    for file in facts.files.values() {
        if file.path == declaration {
            continue;
        }
        let v = &file.visibility;
        let factory = v
            .inferred
            .iter()
            .any(|(ty, name)| name == symbol && owners.contains(ty));
        let partial = v.reads.iter().any(|(id, receiver, name)| {
            name == symbol
                && file
                    .project
                    .as_ref()
                    .is_some_and(|project| fields.contains(&(project, &v.parts[id], receiver)))
        });
        let qualified = v.factory_reads.iter().any(|(owner, method, name, args)| {
            name == symbol
                && file.project.as_ref().is_some_and(|project| {
                    let key = (project, owner, method);
                    returns.contains(&key)
                        || (generic.contains(&key) && args.iter().any(|arg| owners.contains(arg)))
                })
        });
        if (factory || partial || qualified)
            && target
                .project
                .as_ref()
                .is_some_and(|project| dotnet_file_scope(facts, file).contains(project))
        {
            callers.insert(file.path.clone());
        }
    }
    callers
}

pub(super) fn swift_callers(
    view: &View,
    symbol: &str,
    definition: &crate::codebase::symbols::SymbolLocation,
    callers: &mut BTreeMap<PathBuf, usize>,
    possible: &mut BTreeSet<PathBuf>,
    warnings: &mut Vec<ImpactWarning>,
) {
    let Facts::Swift(facts) = &view.facts else {
        return;
    };
    let target = &facts.files[&view.abs_file];
    let kind = definition.kind;
    if matches!(kind, "let" | "var") {
        for (owner, lines) in &target.type_bodies {
            if !lines.contains(&definition.line) {
                continue;
            }
            for path in view.reference_files(owner) {
                if !callers.contains_key(&path)
                    && facts.files[&path]
                        .extension_reads
                        .iter()
                        .any(|(ty, reads)| ty == owner && reads.iter().any(|name| name == symbol))
                {
                    possible.insert(path.clone());
                    callers.insert(path, 1);
                }
            }
        }
        if !possible.is_empty() {
            warnings.push(ImpactWarning {
                r#type: "implicit-self",
                message: "A bare name in a Swift extension may read this property through implicit self. A local binding can shadow it.".into(),
            });
        }
    }
    if matches!(kind, "function" | "let" | "var")
        && !callers.is_empty()
        && facts
            .declarations
            .get(symbol)
            .is_some_and(|paths| paths.len() > 1)
    {
        possible.extend(callers.keys().cloned());
        warnings.push(ImpactWarning {
                r#type: "ambiguous-member",
                message: "Several Swift files declare this name. A name reference alone cannot establish which member the receiver selects.".into(),
            });
    }
}
