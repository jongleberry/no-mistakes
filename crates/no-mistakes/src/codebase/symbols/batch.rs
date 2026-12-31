#[derive(Debug, Serialize)]
pub struct SymbolFailure {
    file: String,
    reason: String,
}

#[derive(Debug)]
pub struct SymbolBatch {
    pub entries: Vec<FileEntry>,
    pub roots: Vec<String>,
    pub unanalyzed: Vec<SymbolFailure>,
}

impl SymbolBatch {
    fn finish(args: &SymbolsArgs, results: Vec<Result<FileEntry>>) -> Result<Self> {
        let roots: Vec<_> = args.files.iter().map(|p| p.display().to_string()).collect();
        let mut entries = Vec::new();
        let mut unanalyzed = Vec::new();
        let mut first = None;
        for (file, result) in roots.iter().zip(results) {
            match result {
                Ok(entry) => entries.push(entry),
                Err(error) => {
                    let message = format!("{error:#}");
                    let reason = unsupported_symbol_reason(Path::new(file))
                        .or_else(|| no_mistakes_ts_facts::syntax_error::unlocated(&message))
                        .unwrap_or(&message)
                        .to_owned();
                    unanalyzed.push(SymbolFailure {
                        file: file.clone(),
                        reason,
                    });
                    first.get_or_insert(error);
                }
            }
        }
        if entries.is_empty() {
            if let Some(error) = first {
                return Err(error);
            }
        }
        Ok(Self {
            entries,
            roots,
            unanalyzed,
        })
    }

    pub fn json(&self) -> Result<String> {
        let mut out = Vec::new();
        output::write_batch(self, false, &mut out)?;
        String::from_utf8(out).context("symbols JSON output must be UTF-8")
    }
}
