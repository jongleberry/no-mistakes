use super::extract::url::{is_guaranteed_non_third_party_prefix, static_origin_prefix};
use super::findings::{origin_finding, unanalyzable_finding};
use super::finite::DeferredUrl;
use super::load::LoadedPolicy;
use super::{Application, CspFacts, ParsedOrigin, UnanalyzableReason, UnanalyzableRef};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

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
        let Some(values) = item.expr.expand(facts) else {
            emit_reason(
                diagnostics,
                file,
                item,
                UnanalyzableReason::DynamicUrl(item.directive),
                app,
                csp_label,
            );
            continue;
        };
        let origins = if item.prefix_only {
            collect_prefix_origins(diagnostics, file, item, &values, app, csp_label)
        } else {
            Some(collect_url_origins(
                diagnostics,
                file,
                item,
                &values,
                app,
                csp_label,
            ))
        };
        if let Some(origins) = origins.filter(|_| can_check) {
            emit_disallowed(diagnostics, file, item, &origins, loaded, app, csp_label);
        }
    }
}

fn collect_prefix_origins(
    diagnostics: &mut AnalysisDiagnostics,
    file: &str,
    item: &DeferredUrl,
    prefixes: &[String],
    app: &Application<'_>,
    csp_label: &str,
) -> Option<Vec<ParsedOrigin>> {
    let mut origins = Vec::new();
    for prefix in prefixes {
        if let Some(origin_url) = static_origin_prefix(prefix) {
            record_parsed_url(
                diagnostics,
                file,
                item,
                &origin_url,
                &mut origins,
                app,
                csp_label,
            );
        } else if !is_guaranteed_non_third_party_prefix(prefix) {
            emit_reason(
                diagnostics,
                file,
                item,
                UnanalyzableReason::DynamicUrl(item.directive),
                app,
                csp_label,
            );
            return None;
        }
    }
    Some(origins)
}

fn collect_url_origins(
    diagnostics: &mut AnalysisDiagnostics,
    file: &str,
    item: &DeferredUrl,
    urls: &[String],
    app: &Application<'_>,
    csp_label: &str,
) -> Vec<ParsedOrigin> {
    let mut origins = Vec::new();
    for url in urls {
        record_parsed_url(diagnostics, file, item, url, &mut origins, app, csp_label);
    }
    origins
}

fn record_parsed_url(
    diagnostics: &mut AnalysisDiagnostics,
    file: &str,
    item: &DeferredUrl,
    url: &str,
    origins: &mut Vec<ParsedOrigin>,
    app: &Application<'_>,
    csp_label: &str,
) {
    if let Some(origin) = ParsedOrigin::parse(url) {
        if !origins.contains(&origin) {
            origins.push(origin);
        }
    } else if ParsedOrigin::is_network_like_url(url) {
        emit_reason(
            diagnostics,
            file,
            item,
            UnanalyzableReason::UnparsedUrl(item.directive),
            app,
            csp_label,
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

fn emit_reason(
    diagnostics: &mut AnalysisDiagnostics,
    file: &str,
    item: &DeferredUrl,
    reason: UnanalyzableReason,
    app: &Application<'_>,
    csp_label: &str,
) {
    diagnostics.unanalyzable(
        app.unanalyzable,
        unanalyzable_finding(
            file,
            &UnanalyzableRef {
                line: item.line,
                reason,
            },
            csp_label,
            app.message,
        ),
    );
}
