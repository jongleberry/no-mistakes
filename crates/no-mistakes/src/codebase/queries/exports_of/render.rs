use super::ExportsOfReport;
use crate::codebase::queries::render::Report;
use std::collections::BTreeSet;
use std::io::{self, Write};

impl Report for ExportsOfReport {
    fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        writeln!(w, "{}", self.file)?;
        if let Some(diagnostics) = &self.diagnostics {
            diagnostics.write_human(w)?;
        }
        for export in &self.exports {
            let consumers = if export.importers.is_empty() {
                if self
                    .diagnostics
                    .as_ref()
                    .is_some_and(|diagnostics| diagnostics.is_partial())
                {
                    "(no known importers; partial analysis)".to_string()
                } else {
                    "(no importers)".to_string()
                }
            } else {
                export.importers.join(", ")
            };
            let line = format!(
                "  {} ({}) line {} <- {}",
                export.name, export.kind, export.line, consumers
            );
            writeln!(w, "{line}")?;
        }
        Ok(())
    }

    fn write_paths(&self, w: &mut dyn Write) -> io::Result<()> {
        if let Some(diagnostics) = &self.diagnostics {
            diagnostics.warn_versioned_readers();
        }
        let unique: BTreeSet<&String> = self
            .exports
            .iter()
            .flat_map(|export| export.importers.iter())
            .collect();
        for path in unique {
            writeln!(w, "{path}")?;
        }
        Ok(())
    }
}
