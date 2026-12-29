use crate::fetch::imports::{
    module_specifiers, runtime_import_specifiers, IdentifierReferenceCollector,
};
use crate::fetch::resolve::relative_string;
use crate::fetch::types::FetchOccurrence;
use crate::fetch::visitor::FetchVisitor;
use anyhow::Result;
use no_mistakes_ts_facts::unread::{IncompleteFile, Unread};
use oxc_ast_visit::Visit;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct ParsedFileFacts {
    pub(crate) has_use_client_directive: bool,
    pub(crate) has_use_server_directive: bool,
    pub(crate) fetches: Vec<FetchOccurrence>,
    pub(crate) paths: super::paths::PathFacts,
    /// Specifiers, as written; the traversal resolves them.
    pub(crate) imports: Vec<String>,
    pub(crate) used_imports: Vec<String>,
}

#[derive(Default)]
pub struct ParsedFileCache {
    /// What this request read. The failures become the report's `incompleteFiles`.
    files: HashMap<PathBuf, Result<ParsedFileFacts, Unread>>,
    /// Failures of prepared facts, for files that no route has reached yet.
    /// Prepared facts know no HTTP client helpers, so `helpers` is empty then.
    prepared_failures: HashMap<PathBuf, Unread>,
    missing: HashSet<PathBuf>,
    pub(super) rendered: HashMap<PathBuf, Vec<super::paths::LazyTarget>>,
    /// The fetches report requests binding analysis even with no configured helpers.
    /// Playwright uses its existing prepared call facts.
    helpers: Option<Vec<crate::fetch::helpers::HttpClientHelper>>,
}

impl ParsedFileCache {
    pub fn with_http_client_helpers(
        helpers: &[crate::config::v2::schema::HttpClientHelper],
    ) -> Self {
        Self {
            helpers: Some(crate::fetch::configured_http_client_helpers(helpers)),
            ..Self::default()
        }
    }

    /// The facts of a file that a route reached, or `None` for a file that
    /// could not be read or parsed. [`Self::incomplete_files`] names those.
    pub(crate) fn load_with_session(
        &mut self,
        session: &crate::codebase::analysis_session::AnalysisSession,
        path: &Path,
        root: &Path,
    ) -> Result<Option<ParsedFileFacts>> {
        Ok(self.load_ref(session, path, root)?.cloned())
    }

    pub(super) fn load_ref(
        &mut self,
        session: &crate::codebase::analysis_session::AnalysisSession,
        path: &Path,
        root: &Path,
    ) -> Result<Option<&ParsedFileFacts>> {
        let abs_path = crate::codebase::ts_resolver::normalize_path(path);
        let entry = match self.files.entry(abs_path.clone()) {
            std::collections::hash_map::Entry::Occupied(entry) => {
                return Ok(entry.into_mut().as_ref().ok())
            }
            std::collections::hash_map::Entry::Vacant(entry) => entry,
        };
        if self.missing.contains(&abs_path) {
            anyhow::bail!(
                "missing prepared Playwright facts for {}",
                abs_path.display()
            );
        }
        let collect = |program: &oxc_ast::ast::Program<'_>, source: &str| {
            ParsedFileFacts::from_program_with_helpers(
                &abs_path,
                root,
                source,
                program,
                self.helpers.as_deref(),
            )
        };
        let read = match self.prepared_failures.get(&abs_path) {
            Some(failure) => Err(failure.clone()),
            None => session
                .read_source(&abs_path)
                .map_err(|error| Unread::source(error.to_string()))
                .and_then(|source| session.read_program(&abs_path, &source, collect)),
        };
        Ok(entry.insert(read).as_ref().ok())
    }

    pub(crate) fn insert(&mut self, path: PathBuf, facts: ParsedFileFacts) {
        self.files.insert(path, Ok(facts));
    }

    pub(crate) fn insert_failure(&mut self, path: PathBuf, failure: Unread) {
        self.prepared_failures.insert(path, failure);
    }

    /// Prepared facts were declared for `path` but are not there: a defect of
    /// this program, not of the file.
    pub(crate) fn insert_missing(&mut self, path: PathBuf) {
        self.missing.insert(path);
    }

    /// The files whose calls are unknown, sorted.
    pub fn incomplete_files(&self, root: &Path) -> Vec<IncompleteFile> {
        let mut files: Vec<_> = self
            .files
            .iter()
            .filter_map(|(path, read)| {
                let unread = read.as_ref().err()?;
                Some(unread.at(relative_string(root, path)))
            })
            .collect();
        files.sort();
        files
    }
}

impl ParsedFileFacts {
    pub(crate) fn from_program(
        path: &Path,
        root: &Path,
        source: &str,
        program: &oxc_ast::ast::Program<'_>,
    ) -> Self {
        Self::from_program_with_helpers(path, root, source, program, None)
    }

    pub(crate) fn from_program_with_helpers(
        path: &Path,
        root: &Path,
        source: &str,
        program: &oxc_ast::ast::Program<'_>,
        helpers: Option<&[crate::fetch::helpers::HttpClientHelper]>,
    ) -> Self {
        let mut references = IdentifierReferenceCollector::default();
        references.visit_program(program);
        let referenced_identifiers = references.identifiers;
        let mut used_imports = runtime_import_specifiers(program, &referenced_identifiers);
        let imports = module_specifiers(program);
        let mut visitor = FetchVisitor::new(source, &relative_string(root, path), false, false);
        let semantic = helpers
            .filter(|helpers| {
                referenced_identifiers.contains("fetch")
                    || references.has_awaited_import
                    || (program.source_type.is_jsx() && !used_imports.is_empty())
                    || used_imports.iter().any(|module| module == "react")
                    || crate::fetch::helpers::imports_helper_module(program, helpers)
                    || super::bindings::may_export_value(program)
            })
            .map(|helpers| {
                #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
                tests::BUILDS.set(tests::BUILDS.get() + 1);
                let built = oxc_semantic::SemanticBuilder::new()
                    .with_build_nodes(true)
                    .build(program);
                visitor.configure_helpers_with_semantic(program, helpers, &built.semantic);
                built.semantic
            });
        visitor.visit_program(program);
        let paths = semantic.map_or_else(Default::default, |semantic| {
            super::bindings::collect(program, &semantic, &visitor, &mut used_imports)
        });
        Self {
            has_use_client_directive: program
                .directives
                .iter()
                .any(|directive| directive.directive == "use client"),
            has_use_server_directive: program
                .directives
                .iter()
                .any(|directive| directive.directive == "use server"),
            fetches: visitor.fetches,
            paths,
            imports,
            used_imports,
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
