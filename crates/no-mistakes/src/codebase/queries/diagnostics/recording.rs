impl QueryDiagnostics {
    pub(crate) fn record_python_receivers<'a, I>(&mut self, entries: I, root: &Path)
    where
        I: IntoIterator<Item = (&'a Path, u32, &'a str)>,
    {
        let before = self.incomplete_files.len();
        self.incomplete_files
            .extend(entries.into_iter().map(|(file, line, method)| {
                let mut entry = QueryIncompleteFile::new(
                    rel_str(file, root),
                    Reason::UnprovenPythonReceiver,
                    format!(
                        "a call to `{method}` here uses a receiver whose class cannot be proven"
                    ),
                );
                entry.line = Some(line);
                entry
            }));
        if self.incomplete_files.len() != before {
            self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
            self.partial = true;
        }
    }
}
