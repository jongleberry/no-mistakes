use crate::fetch::imports::{
    collect_identifier_references, module_specifiers, runtime_import_specifiers,
};
use crate::fetch::resolve::relative_string;
use crate::fetch::types::FetchOccurrence;
use crate::fetch::visitor::FetchVisitor;
use anyhow::Result;
use oxc_ast_visit::Visit;
use std::collections::HashMap;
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
    files: HashMap<PathBuf, Result<ParsedFileFacts, String>>,
    helpers: Vec<crate::fetch::helpers::HttpClientHelper>,
}

impl ParsedFileCache {
    pub fn with_http_client_helpers(
        helpers: &[crate::config::v2::schema::HttpClientHelper],
    ) -> Self {
        Self {
            files: HashMap::new(),
            helpers: crate::fetch::configured_http_client_helpers(helpers),
        }
    }

    pub(crate) fn load_with_session(
        &mut self,
        session: &crate::codebase::analysis_session::AnalysisSession,
        path: &Path,
        root: &Path,
    ) -> Result<ParsedFileFacts> {
        let abs_path = crate::codebase::ts_resolver::normalize_path(path);
        if let Some(facts) = self.files.get(&abs_path) {
            return facts.clone().map_err(anyhow::Error::msg);
        }

        let result = (|| {
            let source = session
                .read_source(&abs_path)
                .map_err(|error| anyhow::anyhow!(error.to_string()))?;
            session.with_program(&abs_path, &source, |program, _| {
                ParsedFileFacts::from_program_with_helpers(
                    &abs_path,
                    root,
                    &source,
                    program,
                    &self.helpers,
                )
            })
        })();
        let cached = result.map_err(|error: anyhow::Error| format!("{error:#}"));
        self.files.insert(abs_path, cached.clone());
        cached.map_err(anyhow::Error::msg)
    }

    pub(crate) fn insert(&mut self, path: PathBuf, facts: ParsedFileFacts) {
        self.files.insert(path, Ok(facts));
    }

    pub(crate) fn insert_error(&mut self, path: PathBuf, error: String) {
        self.files.insert(path, Err(error));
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
