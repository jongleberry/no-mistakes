use super::{Limited, ReportSizeLimit, TestPlan};
use std::io::{self, Write};

impl ReportSizeLimit {
    pub(in crate::tests) fn check_cli_compact_json(
        self,
        plan: &mut TestPlan,
    ) -> anyhow::Result<()> {
        if self.0 == usize::MAX || plan.suite_instruction().is_some() {
            return Ok(());
        }
        let encoded = no_mistakes::cli::encode_compact_json_value(serde_json::to_value(&*plan)?);
        let mut counter = Limited {
            remaining: self.0,
            inner: io::sink(),
        };
        if !counter.json(&encoded)? || counter.write_all(b"\n").is_err() {
            self.compact(plan);
        }
        Ok(())
    }

    pub fn node_compact_json(self, mut plan: TestPlan) -> anyhow::Result<String> {
        let encoded = no_mistakes::cli::encode_compact_json_value(serde_json::to_value(&plan)?);
        let mut writer = Limited {
            remaining: self.0,
            inner: Vec::new(),
        };
        if plan.suite_instruction().is_none() && !writer.json(&encoded)? {
            self.compact(&mut plan);
        } else if !writer.inner.is_empty() {
            return Ok(String::from_utf8(writer.inner)?);
        }
        Ok(no_mistakes::cli::to_compact_json_string(&plan)?)
    }
}
