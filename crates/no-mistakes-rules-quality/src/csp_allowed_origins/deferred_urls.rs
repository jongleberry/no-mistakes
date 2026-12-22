use super::extract::url::{is_guaranteed_non_third_party_prefix, static_origin_prefix};
use super::findings::{origin_finding, unanalyzable_finding};
use super::finite::{DeferredUrl, ExpandResult, FiniteExpr, PrefixExpand};
use super::load::LoadedPolicy;
use super::{Application, CspFacts, ParsedOrigin, UnanalyzableReason, UnanalyzableRef};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

struct EvalCtx<'a, F: CspFacts> {
    diagnostics: &'a mut AnalysisDiagnostics,
    file: &'a str,
    item: &'a DeferredUrl,
    app: &'a Application<'a>,
    facts: &'a F,
    csp_label: &'a str,
}

pub(super) fn append_deferred_url_diagnostics(
    diagnostics: &mut AnalysisDiagnostics,
    file: &str,
    deferred_urls: &[DeferredUrl],
    loaded: &LoadedPolicy,
    app: &Application<'_>,
    facts: &impl CspFacts,
    csp_label: &str,
) {
    let can_check = !loaded.policy.is_empty() && loaded.unanalyzable.is_empty();
    for item in deferred_urls {
        let mut origins = Vec::new();
        let mut ctx = EvalCtx {
            diagnostics,
            file,
            item,
            app,
            facts,
            csp_label,
        };
        ctx.evaluate(&item.expr, item.prefix_only, &mut origins);
        if can_check {
            emit_disallowed(
                ctx.diagnostics,
                file,
                item,
                &origins,
                loaded,
                app,
                csp_label,
            );
        }
    }
}

impl<F: CspFacts> EvalCtx<'_, F> {
    fn evaluate(&mut self, expr: &FiniteExpr, prefix_only: bool, origins: &mut Vec<ParsedOrigin>) {
        if let FiniteExpr::Choice(arms) = expr {
            match expr.expand_status(self.facts) {
                ExpandResult::Values(values) => {
                    self.record_values(&values, prefix_only, origins);
                }
                ExpandResult::Overflow => {
                    self.emit_reason(UnanalyzableReason::DynamicUrl(self.item.directive));
                }
                ExpandResult::Unknown => {
                    for arm in arms {
                        self.evaluate(arm, prefix_only, origins);
                    }
                }
            }
            return;
        }
        match expr.expand_with_prefix_fallback(self.facts) {
            PrefixExpand::Full(values) => self.record_values(&values, prefix_only, origins),
            PrefixExpand::PartialPrefix(prefixes) => self.record_values(&prefixes, true, origins),
            PrefixExpand::Failed => {
                self.emit_reason(UnanalyzableReason::DynamicUrl(self.item.directive));
            }
        }
    }

    fn record_values(
        &mut self,
        values: &[String],
        prefix_only: bool,
        origins: &mut Vec<ParsedOrigin>,
    ) {
        if !prefix_only {
            for url in values {
                self.record_parsed_url(url, origins);
            }
            return;
        }
        let mut prefix_origins = Vec::new();
        for prefix in values {
            if let Some(origin_url) = static_origin_prefix(prefix) {
                self.record_parsed_url(&origin_url, &mut prefix_origins);
            } else if !is_guaranteed_non_third_party_prefix(prefix) {
                self.emit_reason(UnanalyzableReason::DynamicUrl(self.item.directive));
                return;
            }
        }
        for origin in prefix_origins {
            if !origins.contains(&origin) {
                origins.push(origin);
            }
        }
    }

    fn record_parsed_url(&mut self, url: &str, origins: &mut Vec<ParsedOrigin>) {
        if let Some(origin) = ParsedOrigin::parse(url) {
            if !origins.contains(&origin) {
                origins.push(origin);
            }
        } else if ParsedOrigin::is_network_like_url(url) {
            self.emit_reason(UnanalyzableReason::UnparsedUrl(self.item.directive));
        }
    }

    fn emit_reason(&mut self, reason: UnanalyzableReason) {
        self.diagnostics.unanalyzable(
            self.app.unanalyzable,
            unanalyzable_finding(
                self.file,
                &UnanalyzableRef {
                    line: self.item.line,
                    reason,
                },
                self.csp_label,
                self.app.message,
            ),
        );
    }
}

fn emit_disallowed(
    diagnostics: &mut AnalysisDiagnostics,
    file: &str,
    item: &DeferredUrl,
    origins: &[ParsedOrigin],
    loaded: &LoadedPolicy,
    app: &Application<'_>,
    csp_label: &str,
) {
    for origin in origins {
        if !loaded
            .policy
            .allows(item.directive, origin, &app.self_origins)
        {
            diagnostics.findings.push(origin_finding(
                file,
                item.line,
                item.directive,
                origin,
                csp_label,
                app.message,
            ));
        }
    }
}
