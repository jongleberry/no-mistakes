use crate::fetch::imports::{
    collect_identifier_references, module_specifiers, runtime_import_specifiers,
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
    helpers: Vec<crate::fetch::helpers::HttpClientHelper>,
}

impl ParsedFileCache {
    pub fn with_http_client_helpers(
        helpers: &[crate::config::v2::schema::HttpClientHelper],
    ) -> Self {
        Self {
            helpers: crate::fetch::configured_http_client_helpers(helpers),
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
        let abs_path = crate::codebase::ts_resolver::normalize_path(path);
        if let Some(read) = self.files.get(&abs_path) {
            return Ok(read.as_ref().ok().cloned());
        }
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
                &self.helpers,
            )
        };
        let read = match self.prepared_failures.get(&abs_path) {
            Some(failure) => session.reread_program(root, &abs_path, failure, collect),
            None => session
                .read_source(&abs_path)
                .map_err(|error| Unread::source(error.to_string()))
                .and_then(|source| session.read_program(&abs_path, &source, collect)),
        };
        let facts = read.as_ref().ok().cloned();
        self.files.insert(abs_path, read);
        Ok(facts)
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
        Self::from_program_with_helpers(path, root, source, program, &[])
    }

    pub(crate) fn from_program_with_helpers(
        path: &Path,
        root: &Path,
        source: &str,
        program: &oxc_ast::ast::Program<'_>,
        helpers: &[crate::fetch::helpers::HttpClientHelper],
    ) -> Self {
        let referenced_identifiers = collect_identifier_references(program);
        let used_imports = runtime_import_specifiers(program, &referenced_identifiers);
        let imports = module_specifiers(program);
        let mut visitor = FetchVisitor::new(source, &relative_string(root, path), false, false);
        visitor.configure_helpers(program, helpers);
        visitor.visit_program(program);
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
            imports,
            used_imports,
        }
    }
}
