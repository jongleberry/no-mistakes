use super::findings::{finding, format_package, stale_exception_finding};
use super::input::PackageLicense;
use super::matching::{
    exact_requirement_key, find_matching_exceptions, is_req_denied, mark_matching_exceptions,
    req_match_keys,
};
use super::options::CompiledOptions;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::BTreeSet;

pub(super) fn evaluate_packages(
    rel: &str,
    packages: &[PackageLicense],
    opts: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let mut used_exceptions = vec![false; opts.exceptions.len()];

    for package in packages {
        evaluate_package(rel, package, opts, &mut used_exceptions, diagnostics);
    }

    if opts.report_stale_exceptions {
        for (index, used) in used_exceptions.into_iter().enumerate() {
            if !used {
                let exc = &opts.exceptions[index];
                diagnostics.findings.push(stale_exception_finding(rel, exc));
            }
        }
    }
}

fn evaluate_package(
    rel: &str,
    package: &PackageLicense,
    opts: &CompiledOptions,
    used_exceptions: &mut [bool],
    diagnostics: &mut AnalysisDiagnostics,
) {
    let raw_trimmed = package.raw_license.trim();
    let effective = opts
        .license_aliases
        .get(&package.raw_license)
        .or_else(|| opts.license_aliases.get(raw_trimmed))
        .map(String::as_str)
        .unwrap_or(raw_trimmed);
    let effective_lower = effective.to_ascii_lowercase();
    let raw_lower = raw_trimmed.to_ascii_lowercase();
    let keys = [effective_lower.as_str(), raw_lower.as_str()];

    if effective.is_empty() || effective_lower == "unknown" {
        if mark_matching_exceptions(&package.name, &keys, opts, used_exceptions) {
            return;
        }
        let label = if effective.is_empty() {
            "<empty>"
        } else {
            effective
        };
        let detail = format!(
            "package `{}` has unknown or blank license `{label}`; map it in `licenseAliases` or add a reasoned entry in `exceptions`.",
            format_package(package),
        );
        diagnostics
            .findings
            .push(finding(rel, &package.name, detail));
        return;
    }

    if opts.denied_license_ids.contains(&effective_lower) {
        if mark_matching_exceptions(&package.name, &keys, opts, used_exceptions) {
            return;
        }
        let detail = format!(
            "package `{}` uses denied license `{effective}`; replace the dependency or add a reasoned entry in `exceptions`.",
            format_package(package),
        );
        diagnostics
            .findings
            .push(finding(rel, &package.name, detail));
        return;
    }

    let expr = match spdx::Expression::parse_mode(effective, opts.parse_mode) {
        Ok(expr) => expr,
        Err(error) => {
            if mark_matching_exceptions(&package.name, &keys, opts, used_exceptions) {
                return;
            }
            let detail = format!(
                "package `{}` has non-SPDX license `{effective}` ({}); map it in `licenseAliases` or add a reasoned entry in `exceptions`.",
                format_package(package),
                error.reason,
            );
            diagnostics
                .findings
                .push(finding(rel, &package.name, detail));
            return;
        }
    };

    if opts.reject_custom_license_references
        && expr.requirements().any(|term| {
            term.req.license.id().is_none()
                || matches!(term.req.addition, Some(spdx::AdditionItem::Other(_)))
        })
    {
        if mark_matching_exceptions(&package.name, &keys, opts, used_exceptions) {
            return;
        }
        let detail = format!(
            "package `{}` uses a custom license reference in `{effective}`. Replace the dependency or add the full expression to `exceptions` with a reason.",
            format_package(package),
        );
        diagnostics
            .findings
            .push(finding(rel, &package.name, detail));
        return;
    }

    if expr.evaluate(|req| !is_req_denied(req, opts)) {
        return;
    }

    if mark_matching_exceptions(&package.name, &keys, opts, used_exceptions) {
        return;
    }

    let mut matched_indices = BTreeSet::new();
    let mut denied_labels = BTreeSet::new();
    // Both iterators visit every requirement in postfix order.
    let mut terms = expr.requirements();
    let allowed = expr.evaluate(|req| {
        let term = terms.next().expect("one span per evaluated requirement");
        if !is_req_denied(req, opts) {
            return true;
        }
        let candidates = if opts.exact_exception_requirements {
            vec![exact_requirement_key(term, effective)]
        } else {
            req_match_keys(req, opts)
        };
        let refs: Vec<&str> = candidates.iter().map(String::as_str).collect();
        let indices = find_matching_exceptions(&package.name, &refs, opts);
        if !indices.is_empty() {
            matched_indices.extend(indices);
            true
        } else {
            denied_labels.insert(req.to_string());
            false
        }
    });

    for index in matched_indices {
        used_exceptions[index] = true;
    }

    if !allowed {
        let denied_list: Vec<String> = denied_labels.into_iter().collect();
        let detail = format!(
            "package `{}` uses denied license expression `{effective}` (denied: {}); replace the dependency or add a reasoned entry in `exceptions`.",
            format_package(package),
            denied_list.join(", "),
        );
        diagnostics
            .findings
            .push(finding(rel, &package.name, detail));
    }
}
