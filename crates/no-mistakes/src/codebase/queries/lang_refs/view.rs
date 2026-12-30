use super::load::{rel, Corpus};
use super::{kind::Frontend, lines};
use crate::codebase::dependencies::graph::rust_test_facts::BuildTargetGap;
use crate::codebase::dependencies::graph::{EdgeKind, ReferenceFacts, UndecidedSources};
use crate::codebase::lang_frontends::{CollectedLangFacts, LangFactMap, PythonMethodResolver};
use crate::codebase::ts_source::SourceStore;
use std::cell::{OnceCell, RefCell};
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
    pub generated_sources: Vec<crate::config::v2::schema::GeneratedSourceConfig>,
    frontend: Frontend,
    pub(super) facts: Facts,
    linked_sources: OnceCell<HashMap<PathBuf, BTreeSet<PathBuf>>>,
    undecided: OnceCell<UndecidedSources>,
    pub(super) python: RefCell<PythonMethodResolver>,
}

pub(super) type LangFactProjection = fn(&CollectedLangFacts) -> &LangFactMap;

type DeclarationInfo = (u32, &'static str);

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
            Facts::Lang(facts, project, _) => super::jvm::unread(self, project(facts)),
            Facts::Swift(facts) => facts.unread_files.iter().cloned().collect(),
            Facts::Dotnet(facts) => facts.unread_files.iter().cloned().collect(),
        }
    }

    pub(super) fn build_target_gaps(&self) -> Vec<(PathBuf, BuildTargetGap)> {
        let Facts::Lang(f, p, _) = &self.facts else {
            return Vec::new();
        };
        let gaps = &p(f).build_target_gaps;
        gaps.iter().map(|(k, v)| (k.clone(), *v)).collect()
    }

    pub(super) fn reference_files(&self, name: &str) -> BTreeSet<PathBuf> {
        self.reference_files_from(&self.abs_file, name)
    }

    pub(super) fn reference_files_from(&self, decl_file: &Path, name: &str) -> BTreeSet<PathBuf> {
        let jvm = super::jvm::siblings(self, decl_file);
        let symbols = jvm.as_ref().map(|jvm| jvm.symbols);
        let facts = self.as_ref_facts();
        let undecided = self.undecided.get_or_init(|| facts.undecided_sources());
        let by_target = self
            .linked_sources
            .get_or_init(|| facts.linked_sources_map(undecided, symbols));
        let empty = BTreeSet::new();
        let linked = by_target.get(decl_file).unwrap_or(&empty);
        let mut python = self.python.borrow_mut();
        let mut users = facts.reference_files(decl_file, name, linked, &mut python, symbols);
        users.extend(jvm.into_iter().flat_map(|jvm| jvm.users(name)));
        users
    }

    pub(super) fn reverse_adjacency(&self) -> HashMap<PathBuf, BTreeSet<PathBuf>> {
        self.as_ref_facts().reverse_adjacency()
    }

    pub(super) fn as_ref_facts(&self) -> ReferenceFacts<'_> {
        match &self.facts {
            Facts::Lang(facts, _, (_, EdgeKind::PhpUse)) => ReferenceFacts::Php(facts),
            Facts::Lang(facts, project, (import_kind, ref_kind)) => {
                ReferenceFacts::Lang(project(facts), *import_kind, *ref_kind)
            }
            Facts::Swift(facts) => ReferenceFacts::Swift(facts.as_ref()),
            Facts::Dotnet(facts) => ReferenceFacts::Dotnet(facts.as_ref()),
        }
    }

    pub(super) fn declaration_info_in(&self, path: &Path, name: &str) -> Option<DeclarationInfo> {
        super::view_meta::declarations(&self.facts, path)?
            .filter(|(n, _, _)| *n == name)
            .map(|(_, line, kind)| (line, kind))
            .min()
    }

    pub(crate) fn is_test_file(&self, path: &Path, runnable_only: bool) -> bool {
        super::view_meta::is_test_file(&self.facts, &self.root, path, runnable_only)
    }

    pub(super) fn import_line(&self, specifier: &str) -> Option<u32> {
        if let Facts::Lang(facts, project, _) = &self.facts {
            let file = project(facts).files.get(&self.abs_file)?;
            if let Some(line) = file.import_lines.get(specifier) {
                return Some(*line);
            }
        }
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
            generated_sources: corpus.config.generated_sources.clone(),
            frontend,
            facts,
            linked_sources: OnceCell::new(),
            undecided: OnceCell::new(),
            python: RefCell::default(),
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "cached_view_tests.rs"]
mod tests;
