use super::DeadExportsReport;
use crate::codebase::queries::render::Report;
use std::io::{self, Write};
use std::process::ExitCode;

impl super::DeadResult {
    /// An uncertain export is reported, but it is not a finding.
    pub(super) fn dead(&self) -> bool {
        !self.referenced && !self.uncertain && self.reason.is_none()
    }
}

impl DeadExportsReport {
    pub(super) fn exit_code(&self) -> ExitCode {
        if self.any_dead {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    }
}

impl Report for DeadExportsReport {
    fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        writeln!(w, "{}", self.file)?;
        self.diagnostics.write_human(w)?;
        for result in &self.results {
            let suffix = if result.generated { " [generated]" } else { "" };
            let line = if let Some(reason) = result.reason {
                let reasons = std::iter::once(reason)
                    .chain(result.additional_reasons.iter().copied())
                    .collect::<Vec<_>>()
                    .join(", ");
                let state = if result.uncertain {
                    "uncertain"
                } else {
                    "retained"
                };
                format!(
                    "  {}: {state} ({reasons}, {} importers){suffix}",
                    result.name, result.importer_count
                )
            } else if result.referenced {
                format!(
                    "  {}: referenced ({}){suffix}",
                    result.name, result.importer_count
                )
            } else if result.uncertain {
                format!(
                    "  {}: no known use, but one cannot be ruled out{suffix}",
                    result.name
                )
            } else if self.diagnostics.is_partial() {
                format!(
                    "  {}: no known importers (partial analysis){suffix}",
                    result.name
                )
            } else if result.generated {
                format!(
                    "  {}: DEAD (generated; edit generator inputs and regenerate instead of editing this file)",
                    result.name
                )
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
