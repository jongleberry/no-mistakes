use super::options::CompiledOptions;

pub(super) fn is_req_denied(req: &spdx::LicenseReq, opts: &CompiledOptions) -> bool {
    let keys = req_match_keys(req);
    keys.iter().any(|key| {
        opts.denied_license_ids.contains(key)
            || opts
                .denied_license_prefixes
                .iter()
                .any(|prefix| key.starts_with(prefix))
    })
}

pub(super) fn req_match_keys(req: &spdx::LicenseReq) -> Vec<String> {
    let mut keys = Vec::with_capacity(2);
    let full = req.to_string().to_ascii_lowercase();
    keys.push(full.clone());
    match &req.license {
        spdx::LicenseItem::Spdx { id, .. } => {
            let name = id.name.to_ascii_lowercase();
            if name != full {
                keys.push(name);
            }
        }
        spdx::LicenseItem::Other { .. } => {
            let item = req.license.to_string().to_ascii_lowercase();
            if item != full {
                keys.push(item);
            }
        }
    }
    keys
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
    used_exceptions: &mut [bool],
) -> bool {
    let indices = find_matching_exceptions(package_name, license_keys, opts);
    if indices.is_empty() {
        return false;
    }
    for index in indices {
        used_exceptions[index] = true;
    }
    true
}
