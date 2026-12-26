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

#[cfg(test)]
mod tests;
