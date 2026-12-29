#[cfg(test)]
mod app_tests;
mod call_shapes;
mod css;
pub mod extract_app;
pub mod extract_playwright;
pub mod helper_references;
mod jsx_resolve;
mod regex_mod;
pub mod scoped_defaults;
mod status_visitor;
#[cfg(test)]
mod tests;
mod text_locator_calls;
pub mod text_locators;
mod values;
use crate::facts::selectors as types;

pub trait ModuleMatcher {
    fn modules_match(
        &self,
        configured: &str,
        imported: &str,
        importing_file: &std::path::Path,
    ) -> bool;
}

pub use extract_app::{
    collect_app_selectors_from_candidates, extract_app_selectors,
    extract_app_selectors_from_program_from_visible_deferred, extract_app_selectors_with_regexes,
    extract_app_selectors_with_regexes_from_visible,
    extract_app_selectors_with_regexes_from_visible_cached,
};
pub use extract_playwright::{
    extract_playwright_selector_occurrences_and_wrapper_calls_from_program,
    extract_playwright_selector_occurrences_from_program,
};
pub use helper_references::extract_playwright_helper_reference_occurrences_from_program;
pub use regex_mod::{compile_selector_regexes, compile_selector_regexes_with_html_ids};
pub use text_locators::{
    extract_playwright_text_locator_occurrences_from_program, text_locators_with_semantic,
};
pub use types::HTML_ID_ATTRIBUTE;
pub use types::{
    AppSelector, AppSelectorValue, PlaywrightSelector, SelectorMatcher, SelectorRegexes,
    TemplatePattern,
};
pub use values::{
    collect_static_export_values, resolve_deferred_import, DeferredValues, FileValues,
    StaticExportCache, StaticValue,
};

const SOURCE_EXTS: &[&str] = &["ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs"];

pub fn compile_selector_attribute_value_regex(attributes: &[String]) -> Option<regex::Regex> {
    if attributes.is_empty() {
        return None;
    }
    let escaped: Vec<String> = attributes.iter().map(|a| regex::escape(a)).collect();
    let pattern = format!(
        r#"(?:^|[^A-Za-z0-9_\-])(?P<attr>{})\s*=\s*(?:"(?P<dq>[^"{{}}$]*)"|'(?P<sq>[^'{{}}$]*)')"#,
        escaped.join("|")
    );
    regex::Regex::new(&pattern).ok()
}

pub fn scan_selector_attribute_values(
    attributes: &[String],
    lines: &[String],
) -> Vec<(String, String)> {
    let Some(re) = compile_selector_attribute_value_regex(attributes) else {
        return Vec::new();
    };
    scan_selector_attribute_values_with_regex(&re, lines)
}

pub fn scan_selector_attribute_values_with_regex(
    re: &regex::Regex,
    lines: &[String],
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in lines {
        for caps in re.captures_iter(line) {
            let attr = &caps["attr"];
            let value = caps
                .name("dq")
                .or_else(|| caps.name("sq"))
                .map(|m| m.as_str())
                .unwrap_or("");
            if !value.is_empty() {
                out.push((attr.to_string(), value.to_string()));
            }
        }
    }
    out
}

pub fn is_source_file(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| SOURCE_EXTS.contains(&extension))
}

pub fn is_skipped_dir(path: &std::path::Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| matches!(name, ".git" | "node_modules" | "target" | "dist" | "build"))
}

pub fn extract_playwright_selectors(
    source: &str,
    selector_attributes: &[String],
    test_id_attributes: &[String],
) -> Vec<PlaywrightSelector> {
    let regexes = regex_mod::compile_selector_regexes(
        selector_attributes,
        &std::collections::BTreeMap::new(),
    );
    crate::ast::with_program(
        std::path::Path::new("fixture.ts"),
        source,
        |program, source| {
            extract_playwright::extract_playwright_selector_occurrences_from_program(
                program,
                source,
                &regexes,
                test_id_attributes,
                &[],
            )
            .into_iter()
            .map(|o| o.value)
            .collect()
        },
    )
    .expect("fixture should parse")
}
