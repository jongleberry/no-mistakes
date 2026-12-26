use anyhow::{bail, Result};

/// Which sections to include in the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataPwInclude {
    pub source: bool,
    pub test: bool,
}

impl Default for DataPwInclude {
    fn default() -> Self {
        Self {
            source: true,
            test: true,
        }
    }
}

impl DataPwInclude {
    /// Parse a comma-separated `--include` spec (subset of `source,test`).
    /// `None` includes both sections.
    pub fn parse(spec: Option<&str>) -> Result<Self> {
        let Some(spec) = spec else {
            return Ok(Self::default());
        };
        let mut include = Self {
            source: false,
            test: false,
        };
        for raw in spec.split(',') {
            match raw.trim() {
                "" => continue,
                "source" => include.source = true,
                "test" => include.test = true,
                other => bail!("unknown --include section: {other} (expected source,test)"),
            }
        }
        if !include.source && !include.test {
            bail!("--include must name at least one of: source,test");
        }
        Ok(include)
    }
}
