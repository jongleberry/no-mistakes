use super::judge::{self, Hit};
use super::words::{self, Dialect};
use super::{SkipAnnotationScope, RULE_ID};
use crate::runner_policy::matrix::commands::{expand, Variant};
use crate::script_expressions::{step_run_lines, StepRun};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::{Mapping, Value};

mod bodies;
use bodies::{bodies, Body};

mod findings;
use findings::{script_finding, workflow_finding, workflow_line};

mod annotations;
use annotations::{line_scope_attributable, step_skipped, yaml_line_skipped};

pub struct Policy<'a> {
    pub hosts: &'a [String],
    pub helpers: &'a [String],
    pub low: Option<Unanalyzable>,
    /// Applies at both efforts to commands nested past the depth limit.
    pub unanalyzable: Unanalyzable,
    pub strict: bool,
    pub skip_scope: SkipAnnotationScope,
}

impl Policy<'_> {
    fn hits(
        &self,
        script: &str,
        env: Option<&Mapping>,
        skip_scope: Option<SkipAnnotationScope>,
        dialect: Dialect,
    ) -> Vec<Hit> {
        let hits = judge::scan_script(
            script,
            dialect,
            self.helpers,
            self.low.is_some(),
            self.strict,
            env,
            skip_scope,
        );
        judge::filter_trusted(hits, self.hosts)
    }

    fn record(&self, diagnostics: &mut AnalysisDiagnostics, hit: &Hit, finding: RuleFinding) {
        let policy = if hit.too_deep || hit.uncertain_stdout {
            Some(self.unanalyzable)
        } else {
            self.low.filter(|_| hit.unanalyzable)
        };
        if let Some(policy) = policy {
            diagnostics.unanalyzable(policy, finding);
        } else {
            diagnostics.findings.push(finding);
        }
    }
}

pub fn check_workflow(
    rel: &str,
    source: &str,
    value: &Value,
    action: bool,
    policy: &Policy<'_>,
) -> AnalysisDiagnostics {
    let source = source.trim_start_matches('\u{feff}');
    let located = step_run_lines(source, action);
    let lines: Vec<&str> = source.lines().collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for body in bodies(action, value) {
        let place = located
            .iter()
            .find(|item| item.job == body.job && item.step == body.step);
        if policy.skip_scope == SkipAnnotationScope::Step
            && step_skipped(&lines, place, body.script)
        {
            continue;
        }
        let skip_scope = Some(policy.skip_scope).filter(|scope| {
            *scope == SkipAnnotationScope::Step
                || line_scope_attributable(&lines, place, body.script)
        });
        let mut seen = std::collections::BTreeSet::new();
        // Expansion splits adjacent commands across rendered lines. Read the
        // original shell comments once so every piece shares its source skip.
        let source_skips = std::cell::LazyCell::new(|| {
            words::parse_step(body.script, body.dialect, policy.strict, true)
                .skip_lines
                .into_iter()
                .filter_map(|line| place?.lines.get(line - 1).map(|(number, _)| *number))
                .collect::<std::collections::BTreeSet<_>>()
        });
        let mut scan = |script: &str, variant: Variant| {
            let remapped = variant.remap(place, script);
            let location = remapped.as_ref().or(place);
            let mut current = Vec::new();
            for hit in policy.hits(script, body.env, skip_scope, body.dialect) {
                let line = workflow_line(location, hit.line);
                if skip_scope == Some(SkipAnnotationScope::Line)
                    && (yaml_line_skipped(&lines, place, line)
                        || (remapped.is_some() && source_skips.contains(&line)))
                {
                    continue;
                }
                let finding = workflow_finding(rel, &body, location, &hit, policy.strict);
                // A literal download next to a matrix command occurs in every row.
                if variant.expanded() || !seen.is_empty() {
                    let key = (line, finding.message.clone());
                    if seen.contains(&key) {
                        continue;
                    }
                    current.push(key);
                }
                policy.record(&mut diagnostics, &hit, finding);
            }
            seen.extend(current);
        };
        let complete = !action
            && body.script.contains("${{")
            && value
                .get("jobs")
                .and_then(|jobs| jobs.get(&body.job))
                .and_then(Value::as_mapping)
                .is_some_and(|job| {
                    expand(job, body.script, |script, variant| scan(&script, variant))
                });
        if !complete {
            scan(body.script, Variant::default());
        }
    }
    diagnostics
}

pub fn check_shell(rel: &str, source: &str, policy: &Policy<'_>) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    for hit in policy.hits(
        source.trim_start_matches('\u{feff}'),
        None,
        Some(policy.skip_scope),
        Dialect::Bourne,
    ) {
        let finding = script_finding(rel, &hit, policy.strict);
        policy.record(&mut diagnostics, &hit, finding);
    }
    diagnostics
}

#[cfg(test)]
mod tests;
