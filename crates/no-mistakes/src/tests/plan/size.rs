use super::TestPlan;
use std::io::{self, Write};

mod compact;

#[derive(Clone, Copy, Debug)]
pub struct ReportSizePolicy {
    #[doc(hidden)]
    pub limit: ReportSizeLimit,
    #[doc(hidden)]
    pub json_newline: bool,
}

impl ReportSizePolicy {
    pub fn cli(limit: ReportSizeLimit) -> Self {
        Self {
            limit,
            json_newline: true,
        }
    }

    pub fn node(limit: ReportSizeLimit) -> Self {
        Self {
            limit,
            json_newline: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReportSizeLimit(pub usize);

impl Default for ReportSizeLimit {
    fn default() -> Self {
        // Node's buffer.constants.MAX_STRING_LENGTH, in UTF-16 code units.
        Self(536_870_888)
    }
}

impl std::str::FromStr for ReportSizeLimit {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "off" => Ok(Self(usize::MAX)),
            _ => value
                .parse()
                .map(Self)
                .map_err(|_| "expected a whole character count or off"),
        }
    }
}

impl ReportSizeLimit {
    pub fn compact(self, plan: &mut TestPlan) {
        let size = self.0 + 1;
        let reason = format!("Run the full suite. Selected test report needs at least {size} characters, exceeding the report size limit of {}.", self.0);
        plan.compact(reason);
        plan.execution_targets.clear();
        plan.warnings.retain(|w| {
            !matches!(
                w.r#type.as_str(),
                "runner-environment-unaccounted"
                    | "typescript-config-unaccounted"
                    | "unaccounted-change"
            )
        });
        if plan.comment.is_some() {
            plan.comment = Some(crate::tests::comment_render::render_markdown_plan(plan));
        }
    }

    pub fn check_cli_json(self, plan: &mut TestPlan) -> anyhow::Result<()> {
        if self.0 == usize::MAX || plan.suite_instruction().is_some() {
            return Ok(());
        }
        // Include stdout's trailing newline. Avoid serializing the large reason
        // arrays twice when even their worst-case escaping fits.
        if self.0 > 0 && fits_bound(plan, self.0 - 1) {
            return Ok(());
        }
        let mut counter = Limited {
            remaining: self.0,
            inner: io::sink(),
        };
        if !counter.json(plan)? || counter.write_all(b"\n").is_err() {
            self.compact(plan);
        }
        Ok(())
    }

    pub fn node_json(self, mut plan: TestPlan) -> anyhow::Result<String> {
        let mut writer = Limited {
            remaining: self.0,
            inner: Vec::new(),
        };
        if plan.suite_instruction().is_none() && !writer.json(&plan)? {
            self.compact(&mut plan);
        } else if !writer.inner.is_empty() {
            return Ok(String::from_utf8(writer.inner)?);
        }
        Ok(serde_json::to_string(&plan)?)
    }
}

#[doc(hidden)]
pub struct Limited<W> {
    #[doc(hidden)]
    pub remaining: usize,
    #[doc(hidden)]
    pub inner: W,
}

impl<W: Write> Limited<W> {
    #[doc(hidden)]
    pub fn json(&mut self, value: &impl serde::Serialize) -> serde_json::Result<bool> {
        match serde_json::to_writer(self, value) {
            Ok(()) => Ok(true),
            Err(error) if error.io_error_kind() == Some(io::ErrorKind::WriteZero) => Ok(false),
            Err(error) => Err(error),
        }
    }
}

impl<W: Write> Write for Limited<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // serde_json emits complete string fragments and ASCII punctuation.
        let units = if bytes.is_ascii() {
            bytes.len()
        } else {
            std::str::from_utf8(bytes)
                .map_err(io::Error::other)?
                .encode_utf16()
                .count()
        };
        self.remaining = self
            .remaining
            .checked_sub(units)
            .ok_or(io::ErrorKind::WriteZero)?;
        self.inner.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

// Count the shell with serde so optional fields and future additions are
// included. Restoring the vectors moves only their headers, never their data.
fn fits_bound(plan: &mut TestPlan, remaining: usize) -> bool {
    let mut counter = Limited {
        remaining,
        inner: io::sink(),
    };
    let tests = std::mem::take(&mut plan.selected_tests);
    let fits = matches!(counter.json(plan), Ok(true));
    plan.selected_tests = tests;
    fits && plan.selected_tests.iter_mut().all(|test| {
        let reasons = std::mem::take(&mut test.reasons);
        let fits = matches!(counter.json(test), Ok(true));
        test.reasons = reasons;
        if !fits || counter.remaining == 0 {
            return false;
        }
        counter.remaining -= 1; // separator
        for reason in &test.reasons {
            if reason.via_details.iter().any(Option::is_some) {
                return false;
            }
            // Keys, delimiters and comma, plus at most six bytes per input
            // byte (a JSON control escape). Array entries add quotes and comma.
            let mut bound =
                r#"{"changed_file":"","path":[],"via":[]},"#.len() + 6 * reason.changed_file.len();
            for node in &reason.path {
                bound += 3 + 6 * node.len();
            }
            for edge in &reason.via {
                bound += 3 + 6 * edge.len();
            }
            if bound > counter.remaining {
                return false;
            }
            counter.remaining -= bound;
        }
        true
    })
}

impl TestPlan {
    #[doc(hidden)]
    pub fn compact(&mut self, mut reason: String) {
        if let Some(prior) = self.fallback_reason.take() {
            reason.push(' ');
            reason.push_str(&prior);
        }
        self.fallback_triggered = true;
        self.fallback_reason = Some(reason);
        self.selected_tests.clear();
        self.groups.clear();
        self.unaccounted_changed_files.clear();
    }
}
