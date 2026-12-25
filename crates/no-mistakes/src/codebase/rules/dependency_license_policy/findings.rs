use super::input::PackageLicense;
use super::options::CompiledOptions;
use super::RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn finding(rel: &str, target: &str, detail: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: rel.to_owned(),
        line: 1,
        message: format!("{rel}:1: {detail}"),
        import: None,
        target: Some(target.to_owned()),
        uncovered_lines: Vec::new(),
    }
}

pub(super) fn unanalyzable_finding(rel: &str, line: usize, detail: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: rel.to_owned(),
        line,
        message: format!("{rel}:{line}: {detail}"),
        import: None,
        target: Some("unanalyzable".to_owned()),
        uncovered_lines: Vec::new(),
    }
}

pub(super) fn format_package(package: &PackageLicense) -> String {
    if package.versions.is_empty() {
        package.name.clone()
    } else {
        format!("{}@{}", package.name, package.versions.join(","))
    }
}

pub(super) fn stale_exception_finding(opts: &CompiledOptions, index: usize) -> RuleFinding {
    let exc = &opts.exceptions[index];
    let license_label = if exc.license.is_empty() {
        "<empty>"
    } else {
        exc.license.as_str()
    };
    let scope = match &exc.packages {
        None => "all packages".to_owned(),
        Some(packages) => {
            let list: Vec<&str> = packages.iter().map(String::as_str).collect();
            format!("packages [{}]", list.join(", "))
        }
    };
    opts.config.finding(
        RULE_ID,
        ("exceptions", index),
        format!(
            "stale license exception for `{license_label}` ({scope}) matched no package; remove it from `exceptions`."
        ),
        license_label.to_owned(),
    )
}
