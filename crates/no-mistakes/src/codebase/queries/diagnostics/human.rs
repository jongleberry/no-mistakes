impl QueryDiagnostics {
    pub(crate) fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        if self.partial {
            writeln!(w, "Partial analysis: references may be missing.")?;
            for file in &self.incomplete_files {
                let line = file.line.map(|line| format!(":{line}")).unwrap_or_default();
                writeln!(
                    w,
                    "  {}{} [{}]: {}",
                    file.file, line, file.reason, file.message
                )?;
            }
        }
        Ok(())
    }
}
