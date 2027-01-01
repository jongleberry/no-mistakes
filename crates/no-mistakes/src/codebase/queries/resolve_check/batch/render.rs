use super::{BatchResolveCheckReport, Report, Status};
use std::collections::BTreeSet;
use std::io::{self, Write};
impl Report for BatchResolveCheckReport {
    fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        for (index, result) in self.results.iter().enumerate() {
            if index > 0 {
                writeln!(w)?;
            }
            result.write_human(w)?;
        }
        Ok(())
    }

    fn write_md(&self, w: &mut dyn Write) -> io::Result<()> {
        for (index, result) in self.results.iter().enumerate() {
            if index > 0 {
                writeln!(w)?;
            }
            writeln!(w, "## {}", result.file)?;
            for row in &result.imports {
                match (row.status, &row.resolved) {
                    (Status::Resolved, Some(target)) => {
                        writeln!(w, "- ok: `{}` → `{target}`", row.specifier)?;
                    }
                    (Status::Unresolved, _) => writeln!(w, "- **MISSING:** `{}`", row.specifier)?,
                    (Status::Unknown | Status::UnknownAlias, _) => {
                        writeln!(w, "- unknown: `{}`", row.specifier)?;
                    }
                    (Status::Ignored, _) => {
                        if let Some(by) = &row.ignored_by {
                            writeln!(
                                w,
                                "- ignored: `{}` → `{}` (`{}:{}`: `{}`)",
                                row.specifier, by.path, by.source, by.line, by.pattern
                            )?;
                        }
                    }
                    _ => writeln!(w, "- external: `{}`", row.specifier)?,
                }
            }
            for warning in &result.warnings {
                writeln!(w, "- warning: `{}` — {}", warning.file, warning.message)?;
            }
        }
        Ok(())
    }

    fn write_paths(&self, w: &mut dyn Write) -> io::Result<()> {
        for result in &self.results {
            result.warn_versioned_imports();
        }
        let paths: BTreeSet<&str> = self
            .results
            .iter()
            .flat_map(|result| {
                result
                    .imports
                    .iter()
                    .filter_map(|row| row.resolved.as_deref())
            })
            .collect();
        for path in paths {
            writeln!(w, "{path}")?;
        }
        Ok(())
    }
}
