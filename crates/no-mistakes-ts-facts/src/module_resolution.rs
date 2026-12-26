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
mod tests {
    use super::effective_mode;

    #[test]
    fn defaults_match_typescript_6_module_kinds() {
        for (module, expected) in [
            (None, "bundler"),
            (Some("None"), "classic"),
            (Some("CommonJS"), "bundler"),
            (Some("AMD"), "classic"),
            (Some("UMD"), "classic"),
            (Some("System"), "classic"),
            (Some("ES2015"), "bundler"),
            (Some("ES2020"), "bundler"),
            (Some("ES2022"), "bundler"),
            (Some("ESNext"), "bundler"),
            (Some("Node16"), "node16"),
            (Some("Node18"), "node16"),
            (Some("Node20"), "node16"),
            (Some("NodeNext"), "nodenext"),
            (Some("Preserve"), "bundler"),
        ] {
            assert_eq!(effective_mode(module, None), expected, "{module:?}");
            assert_eq!(
                effective_mode(module, Some("node10")),
                "node10",
                "{module:?}"
            );
        }
    }
}
