/// TypeScript 6's getEmitModuleResolutionKind, after inheriting both options.
/// The catalog and lightweight query loader must choose the same fallback.
pub fn effective_mode<'a>(module: Option<&str>, explicit: Option<&'a str>) -> &'a str {
    if let Some(mode) = explicit {
        return mode;
    }
    let module = module.unwrap_or_default();
    let is = |name: &str| module.eq_ignore_ascii_case(name);
    if is("none") || is("amd") || is("umd") || is("system") {
        "classic"
    } else if is("node16") || is("node18") || is("node20") {
        "node16"
    } else if is("nodenext") {
        "nodenext"
    } else {
        "bundler"
    }
}

/// A missing base may supply either option. An explicit resolution wins;
/// a reset needs a known module (including a module reset) to choose the default.
pub fn mode_is_known<T>(
    missing_base: bool,
    module: &Option<Option<T>>,
    resolution: &Option<Option<T>>,
) -> bool {
    !missing_base
        || matches!(resolution, Some(Some(_)))
        || (resolution.is_some() && module.is_some())
}

#[cfg(test)]
mod tests;
