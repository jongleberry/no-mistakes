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
            emit_dynamic(diagnostics, file, item, app, csp_label);
            continue;
        };
        if item.prefix_only {
            let mut origins = Vec::new();
            let mut all_safe = true;
            for prefix in &values {
                if let Some(origin_url) = static_origin_prefix(prefix) {
                    if let Some(origin) = ParsedOrigin::parse(&origin_url) {
                        if !origins.contains(&origin) {
                            origins.push(origin);
                        }
                    } else if ParsedOrigin::is_network_like_url(&origin_url) {
                        emit_unparsed(diagnostics, file, item, app, csp_label);
                    }
                } else if !is_guaranteed_non_third_party_prefix(prefix) {
                    all_safe = false;
                    break;
                }
            }
            if !all_safe {
                emit_dynamic(diagnostics, file, item, app, csp_label);
            } else if can_check {
                emit_disallowed(diagnostics, file, item, &origins, loaded, app, csp_label);
            }
            continue;
        }
        let mut origins = Vec::new();
        for url in &values {
            if let Some(origin) = ParsedOrigin::parse(url) {
                if !origins.contains(&origin) {
                    origins.push(origin);
                }
            } else if ParsedOrigin::is_network_like_url(url) {
                emit_unparsed(diagnostics, file, item, app, csp_label);
            }
        }
        if can_check {
            emit_disallowed(diagnostics, file, item, &origins, loaded, app, csp_label);
        }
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

fn emit_dynamic(
    diagnostics: &mut AnalysisDiagnostics,
    file: &str,
    item: &DeferredUrl,
    app: &Application<'_>,
    csp_label: &str,
) {
    diagnostics.unanalyzable(
        app.unanalyzable,
        unanalyzable_finding(
            file,
            &UnanalyzableRef {
                line: item.line,
                reason: UnanalyzableReason::DynamicUrl(item.directive),
            },
            csp_label,
            app.message,
        ),
    );
}

fn emit_unparsed(
    diagnostics: &mut AnalysisDiagnostics,
    file: &str,
    item: &DeferredUrl,
    app: &Application<'_>,
    csp_label: &str,
) {
    diagnostics.unanalyzable(
        app.unanalyzable,
        unanalyzable_finding(
            file,
            &UnanalyzableRef {
                line: item.line,
                reason: UnanalyzableReason::UnparsedUrl(item.directive),
            },
            csp_label,
            app.message,
        ),
    );
}
