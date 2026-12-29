use super::DeadExportsReport;
use crate::codebase::queries::render::Report;
use std::io::{self, Write};

impl Report for DeadExportsReport {
    fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        writeln!(w, "{}", self.file)?;
        self.diagnostics.write_human(w)?;
        for result in &self.results {
            let line = if let Some(reason) = result.reason {
                let state = if result.uncertain {
                    "uncertain"
                } else {
                    "retained"
                };
                format!(
                    "  {}: {state} ({reason}, {} importers)",
                    result.name, result.importer_count
                )
            } else if result.referenced {
                format!("  {}: referenced ({})", result.name, result.importer_count)
            } else if result.uncertain {
                format!(
                    "  {}: no known use, but one cannot be ruled out",
                    result.name
                )
            } else if self.diagnostics.is_partial() {
                format!("  {}: no known importers (partial analysis)", result.name)
            } else {
                format!("  {}: DEAD", result.name)
            };
            writeln!(w, "{line}")?;
        }
        Ok(())
    }

    fn write_paths(&self, w: &mut dyn Write) -> io::Result<()> {
        self.diagnostics.warn_versioned_readers();
        for result in &self.results {
            if result.dead() {
                writeln!(w, "{}", result.name)?;
            }
        }
        Ok(())
    }
}
