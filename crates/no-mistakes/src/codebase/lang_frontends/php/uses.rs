use regex::Regex;
use std::sync::OnceLock;

pub(super) type PhpUse<'a> = (Option<&'a str>, String);

pub(super) fn php_use_bindings(source: &str) -> Vec<PhpUse<'_>> {
    let mut uses = Vec::new();
    for cap in php_use_re().captures_iter(source) {
        // A group prefix isn't a binding. Its members are expanded below.
        if !cap[1].ends_with('\\') {
            uses.push((cap.get(2).map(|m| m.as_str()), cap[1].replace('\\', ".")));
        }
    }
    for cap in php_group_use_re().captures_iter(source) {
        let prefix = cap[1].replace('\\', ".");
        for member in cap.get(2).map_or("", |m| m.as_str()).split(',') {
            let mut tokens = member.split_whitespace();
            if let Some(name) = tokens.next() {
                let alias = tokens
                    .find(|word| word.eq_ignore_ascii_case("as"))
                    .and_then(|_| tokens.next());
                uses.push((alias, format!("{prefix}.{name}")));
            }
        }
    }
    uses
}

pub(super) fn extract_php_uses(source: &str, uses: &[PhpUse<'_>]) -> Vec<String> {
    let mut imports = super::extract_named(source, php_use_re());
    for (alias, target) in uses {
        imports.push(target.clone());
        if let Some(alias) = alias {
            imports.push(format!("{alias}={target}"));
        }
    }
    imports.sort();
    imports.dedup();
    imports
}
fn php_group_use_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?m)^\s*use\s+([A-Za-z_\\][A-Za-z0-9_\\]*)\\\{([^}]+)\}").expect("group use")
    })
}
pub(super) fn php_use_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?m)^\s*use\s+([A-Za-z_\\][A-Za-z0-9_\\]*)(?:\s+as\s+([A-Za-z_][A-Za-z0-9_]*))?",
        )
        .expect("use")
    })
}
