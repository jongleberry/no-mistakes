mod api;
pub(crate) mod callee;
pub(crate) mod constants;
mod literals;
mod normalize;
mod owners;
mod regex_sample;
mod statics;
mod visitor;
pub use owners::RegistrationOwners;
pub(crate) use visitor::{project_test, test_bindings, Receivers};
pub mod visits;

/// Both direct extraction and fixture evaluation need a proven project page.
pub fn overrides_project_page(name: &str) -> bool {
    matches!(
        name,
        "baseURL" | "page" | "context" | "contextOptions" | "browser"
    )
}

#[cfg(test)]
mod tests;

pub use api::{
    extract_playwright_url_literals_from_path, extract_playwright_url_literals_from_program,
    extract_playwright_url_literals_with_helpers, extract_playwright_url_occurrences,
    extract_playwright_url_occurrences_from_program,
};

pub fn extract_playwright_urls(source: &str) -> Vec<String> {
    extract_playwright_url_literals_with_helpers(source, &[])
        .into_iter()
        .filter(|url| url.starts_with('/'))
        .collect()
}

pub use constants::static_templates_from_semantic;
pub use visitor::{computed, extract_with_static_templates, option_writes, SuiteUse};
