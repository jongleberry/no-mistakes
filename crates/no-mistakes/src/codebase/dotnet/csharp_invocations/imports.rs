use super::types::{CSharpNamespaceUsing, CSharpStaticUsing, CSharpUsingAlias};
use crate::codebase::dotnet::DotnetFactMap;
use std::path::Path;

// Loaded once per project with linked callers. Ordinary files keep their
// existing file-local lookup without scanning the compilation.
#[derive(Default)]
pub(super) struct Imports<'a> {
    pub aliases: Vec<&'a CSharpUsingAlias>,
    pub statics: Vec<&'a CSharpStaticUsing>,
    pub namespaces: Vec<&'a CSharpNamespaceUsing>,
    pub implicit: Vec<&'a str>,
}

impl<'a> Imports<'a> {
    pub fn collect(facts: &'a DotnetFactMap, project: &Path) -> Self {
        let mut imports = Self::default();
        let Some(owner) = facts.projects.get(project) else {
            return imports;
        };
        imports
            .implicit
            .extend(owner.usings.iter().map(String::as_str));
        for file in owner
            .compile_files
            .iter()
            .filter(|path| !owner.speculative_files.contains(*path))
            .filter_map(|path| facts.files.get(path))
        {
            let inv = &file.invocations;
            imports
                .aliases
                .extend(inv.using_aliases.iter().filter(|u| u.is_global));
            imports
                .statics
                .extend(inv.static_usings.iter().filter(|u| u.is_global));
            imports
                .namespaces
                .extend(inv.namespace_usings.iter().filter(|u| u.is_global));
        }
        imports
    }
}
