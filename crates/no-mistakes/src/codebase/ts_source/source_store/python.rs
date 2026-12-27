use super::{once_lock_slot, SourceStore};
use dashmap::DashMap;
use ruff_python_ast::{token::TokenKind, ModModule};
use ruff_text_size::{Ranged, TextRange};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(super) type Slots = DashMap<PathBuf, Arc<OnceLock<Result<PythonFile, String>>>>;

pub(super) struct PythonFile {
    module: Arc<ModModule>,
    comments: Arc<[TextRange]>,
}

/// What the Python analysis could not prove, for reports with a warnings field.
#[derive(Default)]
pub(super) struct Diagnostics {
    errors: OnceLock<DashMap<PathBuf, String>>,
    import_gaps: OnceLock<Vec<(PathBuf, String)>>,
    unknown_fixture_users: OnceLock<BTreeSet<PathBuf>>,
    unknown_test_users: OnceLock<BTreeSet<PathBuf>>,
    in_report: OnceLock<()>,
    client_gaps: OnceLock<BTreeSet<(PathBuf, usize)>>,
    route_gaps: OnceLock<Vec<(PathBuf, usize, String)>>,
}

impl SourceStore {
    pub(crate) fn python_dynamo(
        &self,
        path: &Path,
        rel: &str,
        source: &str,
    ) -> no_mistakes_dynamodb_engine::facts::DynamoFileFacts {
        let module = self.python_module(path, source).ok();
        no_mistakes_dynamodb_engine::python::extract(rel, source, module.as_deref())
    }

    pub(crate) fn record_python_error(&self, path: &Path, message: String) {
        let errors = self.python_diagnostics.errors.get_or_init(DashMap::new);
        errors.insert(path.to_owned(), message);
    }

    #[doc(hidden)]
    pub fn python_fixture_errors(&self) -> BTreeMap<PathBuf, String> {
        let errors = self.python_diagnostics.errors.get().into_iter();
        errors
            .flat_map(|errors| errors.iter())
            .map(|entry| (entry.key().clone(), entry.value().clone()))
            .collect()
    }

    /// Every report of the caller returns or prints [`Self::python_import_gaps`]
    /// itself, so building the graph does not print them as well.
    #[doc(hidden)]
    pub fn report_python_import_gaps(&self) {
        self.python_diagnostics.in_report.get_or_init(|| ());
    }

    pub(crate) fn record_python_client_gaps(&self, root: &Path, gaps: BTreeSet<(PathBuf, usize)>) {
        let _ = self.python_diagnostics.client_gaps.set(gaps);
        if self.python_diagnostics.in_report.get().is_none() {
            self.print_client_gaps(root);
        }
    }

    #[doc(hidden)]
    pub fn python_client_gaps(&self) -> impl Iterator<Item = (&Path, usize, &'static str)> {
        self.python_diagnostics.client_gaps.get().into_iter().flatten().map(|(path, line)| {
            (path.as_path(), *line, "Cannot determine the local HTTP route from this Python URL. Use a literal path prefix in the f-string.")
        })
    }

    fn print_client_gaps(&self, root: &Path) {
        for (path, line, message) in self.python_client_gaps() {
            let file = super::super::relative_slash_path(root, path);
            eprintln!(
                "{}",
                serde_json::json!({
                    "level": "warning", "kind": "python-http-unresolved", "file": file, "line": line, "message": message
                })
            );
        }
    }

    pub(crate) fn record_django_route_gaps(
        &self,
        root: &Path,
        gaps: Vec<(PathBuf, usize, String)>,
    ) {
        if self.python_diagnostics.route_gaps.set(gaps).is_ok()
            && self.python_diagnostics.in_report.get().is_none()
        {
            self.print_django_gaps(root);
        }
    }

    #[doc(hidden)]
    pub fn django_route_gaps(&self) -> &[(PathBuf, usize, String)] {
        self.python_diagnostics
            .route_gaps
            .get()
            .map_or(&[], Vec::as_slice)
    }

    fn print_django_gaps(&self, root: &Path) {
        for (file, line, message) in self.django_route_gaps() {
            let file = super::super::relative_slash_path(root, file);
            eprintln!(
                "{}",
                serde_json::json!({
                    "level": "warning", "kind": "django-route-unresolved", "file": file, "line": line, "message": message
                })
            );
        }
    }

    /// Imports of first-party modules that no edge represents, with the first
    /// importer of each. Queries without a warnings field get them on stderr.
    pub(crate) fn record_python_import_gaps(&self, root: &Path, gaps: Vec<(PathBuf, String)>) {
        let _ = self.python_diagnostics.import_gaps.set(gaps);
        if self.python_diagnostics.in_report.get().is_none() {
            self.print_python_import_gaps(root);
        }
    }

    /// For a caller that turned stderr off and has no field to return them in.
    #[doc(hidden)]
    pub fn print_python_import_gaps(&self, root: &Path) {
        if self.python_diagnostics.in_report.get().is_some() {
            self.print_django_gaps(root);
            self.print_client_gaps(root);
        }
        let gaps = self.python_import_gaps().iter();
        let entries: Vec<_> = gaps
            .map(|(file, message)| {
                let file = super::super::relative_slash_path(root, file);
                serde_json::json!({ "file": file, "message": message })
            })
            .collect();
        if !entries.is_empty() {
            eprintln!(
                "{}",
                serde_json::json!({
                    "level": "warning", "kind": "python-import-unresolved", "imports": entries
                })
            );
        }
    }

    #[doc(hidden)]
    pub fn python_import_gaps(&self) -> &[(PathBuf, String)] {
        let gaps = self.python_diagnostics.import_gaps.get();
        gaps.map_or(&[], Vec::as_slice)
    }

    pub(crate) fn record_unknown_fixture_users(&self, providers: BTreeSet<PathBuf>) {
        let _ = self.python_diagnostics.unknown_fixture_users.set(providers);
    }

    /// Only projected route gaps can widen a plan. Raw URLconfs include
    /// excluded tests and files outside the configured route scope.
    #[doc(hidden)]
    pub fn unknown_fixture_users(&self) -> Option<&BTreeSet<PathBuf>> {
        let fixtures = self.python_diagnostics.unknown_fixture_users.get()?;
        let routes = self.django_route_gaps();
        if routes.is_empty() {
            return Some(fixtures);
        }
        Some(self.python_diagnostics.unknown_test_users.get_or_init(|| {
            let mut files = fixtures.clone();
            files.extend(routes.iter().map(|(path, _, _)| path.clone()));
            files
        }))
    }

    pub fn python_module(&self, path: &Path, source: &str) -> Result<Arc<ModModule>, String> {
        self.with_python_file(path, source, |file| Arc::clone(&file.module))
    }

    pub(crate) fn python_comments(
        &self,
        path: &Path,
        source: &str,
    ) -> Result<Arc<[TextRange]>, String> {
        self.with_python_file(path, source, |file| Arc::clone(&file.comments))
    }

    fn with_python_file<T>(
        &self,
        path: &Path,
        source: &str,
        select: impl FnOnce(&PythonFile) -> T,
    ) -> Result<T, String> {
        let slot = once_lock_slot(self.python.get_or_init(DashMap::new), path.to_path_buf());
        // Keep compact ranges before discarding Ruff's tokens, so a rule can
        // request comments before or after a consumer of the same syntax tree.
        slot.get_or_init(|| {
            let parsed = ruff_python_parser::parse_module(source).map_err(|e| e.to_string())?;
            let comments = parsed
                .tokens()
                .iter()
                .filter(|token| token.kind() == TokenKind::Comment)
                .map(Ranged::range)
                .collect();
            Ok(PythonFile {
                module: Arc::new(parsed.into_syntax()),
                comments,
            })
        })
        .as_ref()
        .map(select)
        .map_err(Clone::clone)
    }
}

/// Parses without keeping the tree, for files that only one consumer reads.
pub(crate) fn parse_python(source: &str) -> Result<ModModule, String> {
    ruff_python_parser::parse_module(source)
        .map(ruff_python_parser::Parsed::into_syntax)
        .map_err(|error| error.to_string())
}
