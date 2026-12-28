impl SourceStore {
    pub(crate) fn record_python_client_gaps(&self, root: &Path, gaps: BTreeSet<(PathBuf, usize)>) {
        let _ = self.python_diagnostics.client_gaps.set(gaps);
        if self.python_diagnostics.in_report.get().is_none() {
            self.print_client_gaps(root);
        }
    }

    #[doc(hidden)]
    pub fn python_client_gaps(&self) -> impl Iterator<Item = (&Path, usize, &'static str)> {
        self.python_diagnostics.client_gaps.get().into_iter().flatten().map(|(path, line)| {
            (path.as_path(), *line, "Cannot prove the Python HTTP client or route. Use a known client and a literal local host and path prefix.")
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
}
