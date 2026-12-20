use super::kind::Frontend;
use super::lines;
use super::load::{rel, Corpus};
use crate::codebase::dependencies::graph::{EdgeKind, ReferenceFacts};
use crate::codebase::lang_frontends::{CollectedLangFacts, LangFactMap};
use crate::codebase::ts_source::SourceStore;
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct View {
    pub root: PathBuf,
    pub rel_file: String,
    pub declarations: Vec<String>,
    pub imports: Vec<String>,
    pub sources: Arc<SourceStore>,
    pub abs_file: PathBuf,
    frontend: Frontend,
    pub(super) facts: Facts,
    linked_sources: OnceCell<BTreeSet<PathBuf>>,
}

pub(super) type LangFactProjection = fn(&CollectedLangFacts) -> &LangFactMap;

pub(super) enum Facts {
    Lang(
        Arc<CollectedLangFacts>,
        LangFactProjection,
        (EdgeKind, EdgeKind),
    ),
    Swift(Arc<crate::codebase::swift::SwiftFactMap>),
    Dotnet(Arc<crate::codebase::dotnet::DotnetFactMap>),
}

impl View {
    pub(super) fn frontend(&self) -> Frontend {
        self.frontend
    }

    pub(super) fn unread_files(&self) -> Vec<PathBuf> {
        match &self.facts {
            Facts::Lang(facts, project, _) => project(facts).unread_files.iter().cloned().collect(),
            Facts::Swift(facts) => facts.unread_files.iter().cloned().collect(),
            Facts::Dotnet(facts) => facts.unread_files.iter().cloned().collect(),
        }
    }

    pub(super) fn reference_files(&self, name: &str) -> BTreeSet<PathBuf> {
        self.reference_files_in(&self.abs_file, name, true)
    }

    pub(super) fn reference_files_from(&self, decl_file: &Path, name: &str) -> BTreeSet<PathBuf> {
        self.reference_files_in(decl_file, name, false)
    }

    fn reference_files_in(&self, decl_file: &Path, name: &str, cache: bool) -> BTreeSet<PathBuf> {
        let facts = self.as_ref_facts();
        if cache {
            let linked = self
                .linked_sources
                .get_or_init(|| facts.linked_sources(decl_file));
            facts.reference_files(decl_file, name, linked)
        } else {
            let linked = facts.linked_sources(decl_file);
            facts.reference_files(decl_file, name, &linked)
        }
    }

    pub(super) fn reverse_adjacency(&self) -> HashMap<PathBuf, BTreeSet<PathBuf>> {
        self.as_ref_facts().reverse_adjacency()
    }

    fn as_ref_facts(&self) -> ReferenceFacts<'_> {
        match &self.facts {
            Facts::Lang(facts, project, (import_kind, ref_kind)) => {
                ReferenceFacts::Lang(project(facts), *import_kind, *ref_kind)
            }
            Facts::Swift(facts) => ReferenceFacts::Swift(facts.as_ref()),
            Facts::Dotnet(facts) => ReferenceFacts::Dotnet(facts.as_ref()),
        }
    }

    pub(super) fn declaration_line(&self, name: &str) -> Option<u32> {
        let positions = match &self.facts {
            Facts::Lang(facts, project, _) => {
                &project(facts).files.get(&self.abs_file)?.declaration_lines
            }
            Facts::Swift(facts) => &facts.files.get(&self.abs_file)?.declaration_lines,
            Facts::Dotnet(facts) => &facts.files.get(&self.abs_file)?.declaration_lines,
        };
        // Frontends store source lines in the same sorted order as declaration names.
        let index = self
            .declarations
            .binary_search_by(|item| item.as_str().cmp(name))
            .ok()?;
        positions.get(index).copied()
    }

    pub(super) fn declaration_kind(&self, name: &str) -> &'static str {
        self.declaration_info_in(&self.abs_file, name)
            .map_or("declaration", |(_, kind)| kind)
    }

    pub(super) fn declaration_info_in(
        &self,
        path: &Path,
        name: &str,
    ) -> Option<(u32, &'static str)> {
        super::view_meta::declaration_info_in(&self.facts, path, name)
    }

    pub(crate) fn is_test_file(&self, path: &Path, runnable_only: bool) -> bool {
        super::view_meta::is_test_file(&self.facts, &self.root, path, runnable_only)
    }

    pub(super) fn import_line(&self, specifier: &str) -> Option<u32> {
        lines::first_import_line(&self.sources, &self.abs_file, specifier)
    }

    pub(super) fn swift(
        corpus: &Corpus,
        abs_file: &Path,
        declarations: Vec<String>,
        imports: Vec<String>,
        facts: Arc<crate::codebase::swift::SwiftFactMap>,
    ) -> Self {
        Self::assemble(
            corpus,
            abs_file,
            Frontend::Swift,
            declarations,
            imports,
            Facts::Swift(facts),
        )
    }

    pub(super) fn dotnet(
        corpus: &Corpus,
        abs_file: &Path,
        declarations: Vec<String>,
        imports: Vec<String>,
        facts: Arc<crate::codebase::dotnet::DotnetFactMap>,
    ) -> Self {
        Self::assemble(
            corpus,
            abs_file,
            Frontend::Dotnet,
            declarations,
            imports,
            Facts::Dotnet(facts),
        )
    }

    #[expect(clippy::too_many_arguments, reason = "internal View constructor")]
    pub(super) fn lang(
        corpus: &Corpus,
        abs_file: &Path,
        frontend: Frontend,
        declarations: Vec<String>,
        imports: Vec<String>,
        facts: Arc<CollectedLangFacts>,
        project: LangFactProjection,
        edge_kinds: (EdgeKind, EdgeKind),
    ) -> Self {
        Self::assemble(
            corpus,
            abs_file,
            frontend,
            declarations,
            imports,
            Facts::Lang(facts, project, edge_kinds),
        )
    }

    fn assemble(
        corpus: &Corpus,
        abs_file: &Path,
        frontend: Frontend,
        declarations: Vec<String>,
        imports: Vec<String>,
        facts: Facts,
    ) -> Self {
        Self {
            root: corpus.root.clone(),
            rel_file: rel(abs_file, &corpus.root),
            declarations,
            imports,
            sources: Arc::clone(&corpus.sources),
            abs_file: abs_file.to_path_buf(),
            frontend,
            facts,
            linked_sources: OnceCell::new(),
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "cached_view_tests.rs"]
mod tests;
