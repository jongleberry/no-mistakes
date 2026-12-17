use super::options::CompiledOptions;
use no_mistakes_rule_kernel::allow_usage::AllowUsage;

pub(super) fn is_req_denied(req: &spdx::LicenseReq, opts: &CompiledOptions) -> bool {
    let keys = req_match_keys(req, opts);
    // Prefixes apply to the parsed term, never to synthesized legacy spellings.
    keys.iter().any(|key| opts.denied_license_ids.contains(key))
        || opts
            .denied_license_prefixes
            .iter()
            .any(|prefix| keys[0].starts_with(prefix))
}

pub(super) fn req_match_keys(req: &spdx::LicenseReq, opts: &CompiledOptions) -> Vec<String> {
    let full = req.to_string().to_ascii_lowercase();
    let mut keys = vec![full.clone()];
    let base = match &req.license {
        spdx::LicenseItem::Spdx { id, .. } => id.name.to_ascii_lowercase(),
        spdx::LicenseItem::Other(_) => req.license.to_string().to_ascii_lowercase(),
    };
    if base != full {
        keys.push(base.clone());
    }
    // The SPDX parser normalizes legacy GNU postfixes to -or-later.
    // Keep the WITH suffix when generating equivalent full requirements.
    if opts.parse_mode.allow_postfix_plus_on_gpl && req.license.id().is_some_and(|id| id.is_gnu()) {
        if let Some(stem) = base.strip_suffix("-or-later") {
            for legacy in [format!("{stem}+"), format!("{stem}-only+")] {
                keys.push(full.replacen(&base, &legacy, 1));
                if base != full {
                    keys.push(legacy);
                }
            }
        }
    }
    keys
}

pub(super) fn exact_requirement_key(
    term: &spdx::expression::ExpressionReq,
    source: &str,
) -> String {
    // The parser's span covers the ID alone. Preserve the reported spelling
    // before GNU postfix normalization and restore modifiers from the term.
    let end = term.span.end as usize;
    let mut key = source[term.span.start as usize..end].to_ascii_lowercase();
    if source[end..].trim_start().starts_with('+') {
        key.push('+');
    }
    if let Some(addition) = &term.req.addition {
        key.push_str(" with ");
        key.push_str(&addition.to_string().to_ascii_lowercase());
    }
    key
}

pub(super) fn find_matching_exceptions(
    package_name: &str,
    license_keys: &[&str],
    opts: &CompiledOptions,
) -> Vec<usize> {
    opts.exceptions
        .iter()
        .enumerate()
        .filter_map(|(index, exc)| {
            let pkg_ok = exc
                .packages
                .as_ref()
                .is_none_or(|packages| packages.contains(package_name));
            let lic_ok = license_keys.contains(&exc.license_lower.as_str());
            (pkg_ok && lic_ok).then_some(index)
        })
        .collect()
}

pub(super) fn mark_matching_exceptions(
    package_name: &str,
    license_keys: &[&str],
    opts: &CompiledOptions,
    usage: &AllowUsage,
) -> bool {
    let indices = find_matching_exceptions(package_name, license_keys, opts);
    if indices.is_empty() {
        return false;
    }
    for index in indices {
        usage.mark(index);
    }
    true
}
