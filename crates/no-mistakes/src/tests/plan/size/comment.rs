use super::{Limited, ReportSizeLimit};
use crate::tests::plan::threshold::PlanOutput;
use crate::tests::{PlanArgs, PlanFormat, TestPlan};
use std::fmt;
use std::io;

#[derive(Clone, Copy, Debug)]
pub(in crate::tests) struct ReportSizePolicy {
    pub(in crate::tests) limit: ReportSizeLimit,
    pub(in crate::tests) json_newline: bool,
}

impl ReportSizePolicy {
    pub(in crate::tests) fn cli(limit: ReportSizeLimit) -> Self {
        Self {
            limit,
            json_newline: true,
        }
    }

    pub(in crate::tests) fn node(limit: ReportSizeLimit) -> Self {
        Self {
            limit,
            json_newline: false,
        }
    }
}

const COMMENT_FIELD_UNITS: usize = ",\"comment\":\"\"".len();

fn json_format(args: &PlanArgs) -> bool {
    args.json
        || matches!(
            args.format,
            None | Some(PlanFormat::Json | PlanFormat::CompactJson)
        )
}

impl PlanOutput {
    pub(in crate::tests) fn finish_prepared(
        &self,
        prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
        plan: &mut TestPlan,
        args: &PlanArgs,
    ) -> anyhow::Result<()> {
        let size = self.json_comment_size(plan, args);
        let comment = (args.include_comment && json_format(args) && size.is_none())
            .then(|| args.warning_files());
        plan.finish_with_files(comment, &prepared.config.tests.swift.packages);
        prepared.apply_native_filters(plan);
        if let Some(size) = size {
            size.limit.render_json_comment(
                plan,
                size.json_newline,
                args.format == Some(PlanFormat::CompactJson),
                args.warning_files(),
            )?;
        }
        Ok(())
    }

    fn json_comment_size(&self, plan: &TestPlan, args: &PlanArgs) -> Option<ReportSizePolicy> {
        self.report_size.filter(|size| {
            json_format(args)
                && args.include_comment
                && plan.suite_instruction().is_none()
                && size.limit.0 != usize::MAX
        })
    }
}

impl ReportSizeLimit {
    pub(in crate::tests) fn render_json_comment(
        self,
        plan: &mut TestPlan,
        newline: bool,
        compact: bool,
        files: crate::tests::WarningFiles,
    ) -> anyhow::Result<()> {
        let budget = self.0.saturating_sub(usize::from(newline));
        let mut counter = Limited {
            remaining: budget,
            inner: io::sink(),
        };
        let report_fits = if compact {
            let encoded =
                no_mistakes::cli::encode_compact_json_value(serde_json::to_value(&*plan)?);
            counter.json(&encoded)?
        } else {
            counter.json(plan)?
        };
        let fits = report_fits && counter.remaining >= COMMENT_FIELD_UNITS && {
            let mut comment = JsonEscaped {
                remaining: counter.remaining - COMMENT_FIELD_UNITS,
                output: String::new(),
                exceeded: false,
            };
            if crate::tests::comment_render::write_markdown_plan(plan, &mut comment, files).is_ok()
                && !comment.exceeded
            {
                plan.comment = Some(comment.output);
                true
            } else {
                false
            }
        };
        if !fits {
            self.compact(plan);
            plan.comment = Some(crate::tests::comment_render::render_markdown_plan(plan));
        }
        Ok(())
    }
}

struct JsonEscaped {
    remaining: usize,
    output: String,
    exceeded: bool,
}

impl fmt::Write for JsonEscaped {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let mut units = 0usize;
        for character in text.chars() {
            let Some(total) = units.checked_add(json_character_units(character)) else {
                self.exceeded = true;
                return Err(fmt::Error);
            };
            units = total;
        }
        let Some(left) = self.remaining.checked_sub(units) else {
            self.exceeded = true;
            return Err(fmt::Error);
        };
        self.remaining = left;
        self.output.push_str(text);
        Ok(())
    }
}

fn json_character_units(character: char) -> usize {
    match character {
        '"' | '\\' | '\x08' | '\t' | '\n' | '\x0c' | '\r' => 2,
        control if control <= '\x1f' => 6,
        other => other.len_utf16(),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "comment_tests.rs"]
mod comment_tests;
