use super::super::type_model::CSharpTypeDeclaration;
use super::super::{DotnetFactMap, DotnetFileFacts};
use super::TypeResolution;
use crate::codebase::dependencies::graph::dotnet_file_scope;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

pub(super) fn resolve_type_name(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
    type_name: &str,
) -> TypeResolution {
    resolve_type_name_in_scope(facts, source, type_name, None)
}

pub(super) fn resolve_type_name_in_scope(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
    type_name: &str,
    enclosing: Option<&str>,
) -> TypeResolution {
    super::imports::resolve_alias(facts, source, type_name)
        .unwrap_or_else(|| resolve_name(facts, source, type_name, enclosing))
}

pub(super) fn resolve_name(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
    type_name: &str,
    enclosing: Option<&str>,
) -> TypeResolution {
    let type_name = type_name.trim_start_matches("global::");
    if type_name == "dynamic" {
        return TypeResolution {
            unknown: true,
            ..Default::default()
        };
    }
    let (qualifier, simple) = type_name
        .rsplit_once('.')
        .map_or((None, type_name), |(q, n)| (Some(q), n));
    let Some(declarations) = facts.type_declarations.get(simple) else {
        return TypeResolution::default();
    };
    let scope = cached_file_scope(facts, source);
    if qualifier.is_none() {
        if let Some(identities) = enclosing
            .and_then(|identity| nested_in_enclosing_type(facts, &scope, declarations, identity))
        {
            return TypeResolution {
                unknown: false,
                identities,
            };
        }
    }
    let mut identities = BTreeSet::new();
    for (path, declaration) in declarations {
        if !project_visible(facts, path, &scope)
            || (enclosing.is_some() && qualifier.is_none() && !declaration.nesting.is_empty())
            || !name_visible(facts, source, declaration, qualifier)
        {
            continue;
        }
        identities.insert(declaration.identity.clone());
    }
    TypeResolution {
        unknown: false,
        identities,
    }
}

fn nested_in_enclosing_type(
    facts: &DotnetFactMap,
    scope: &BTreeSet<std::path::PathBuf>,
    declarations: &super::super::type_model::TypeDeclarationIndex,
    enclosing: &str,
) -> Option<BTreeSet<String>> {
    let mut container = enclosing;
    loop {
        let identities: BTreeSet<String> = declarations
            .iter()
            .filter(|(path, declaration)| {
                project_visible(facts, path, scope) && parent_identity(declaration) == container
            })
            .map(|(_, declaration)| declaration.identity.clone())
            .collect();
        if !identities.is_empty() {
            return Some(identities);
        }
        let (parent, _) = container.rsplit_once('.')?;
        container = parent;
    }
}

pub(super) fn parent_identity(declaration: &CSharpTypeDeclaration) -> &str {
    if declaration.nesting.is_empty() {
        return "";
    }
    let leaf = format!(".{}`{}", declaration.name, declaration.arity);
    declaration.identity.strip_suffix(&leaf).unwrap_or_default()
}

pub(crate) fn cached_file_scope(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
) -> Arc<BTreeSet<std::path::PathBuf>> {
    if let Some(cached) = facts.file_scopes.get(&source.path) {
        return cached.clone();
    }
    let scope = dotnet_file_scope(facts, source);
    let shared = if let Some(cached) = facts.shared_file_scopes.get(&scope) {
        cached.clone()
    } else {
        let shared = Arc::new(scope.clone());
        facts
            .shared_file_scopes
            .entry(scope)
            .or_insert(shared)
            .clone()
    };
    facts
        .file_scopes
        .entry(source.path.clone())
        .or_insert(shared)
        .clone()
}

pub(super) fn project_visible(
    facts: &DotnetFactMap,
    path: &Path,
    scope: &BTreeSet<std::path::PathBuf>,
) -> bool {
    scope
        .iter()
        .any(|project| super::super::project_compiles_file(facts, project, path))
}

fn name_visible(
    facts: &DotnetFactMap,
    source: &DotnetFileFacts,
    declaration: &CSharpTypeDeclaration,
    qualifier: Option<&str>,
) -> bool {
    if let Some(qualifier) = qualifier {
        let full = declaration.qualified_path();
        let reference = format!("{qualifier}.{}", declaration.name);
        if full == reference {
            return true;
        }
        let suffix = format!(".{reference}");
        if let Some(prefix) = full
            .strip_suffix(&suffix)
            .map(|full| full.strip_suffix('.').unwrap_or(full))
        {
            return namespace_visible(facts, source, prefix);
        }
        return false;
    }
    if declaration.nesting.is_empty() {
        return namespace_visible(facts, source, &declaration.namespace);
    }
    let leaf = format!(".{}`{}", declaration.name, declaration.arity);
    let Some(container) = declaration.identity.strip_suffix(&leaf) else {
        return false;
    };
    source
        .visibility
        .contracts
        .iter()
        .any(|part| part.identity == container)
}

fn namespace_visible(facts: &DotnetFactMap, source: &DotnetFileFacts, namespace: &str) -> bool {
    if namespace.is_empty() {
        return true;
    }
    if source.namespaces.iter().any(|source_namespace| {
        source_namespace == namespace
            || source_namespace
                .strip_prefix(namespace)
                .is_some_and(|rest| rest.starts_with('.'))
    }) {
        return true;
    }
    source.usings.iter().any(|using| using == namespace)
        || super::imports::in_scope(facts, source)
            .any(|imports| imports.namespaces.contains(namespace))
}
