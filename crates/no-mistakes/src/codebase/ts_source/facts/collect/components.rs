use std::path::Path;
use swc_next_markup_parser::Dialect;

mod expand;
mod mdx;
mod script;
pub(crate) use expand::{expand, expand_missing_with_resolver, record_expansion_gaps, ComponentExpansion};
pub(crate) use script::script;

pub(crate) fn is_mdx(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("mdx")
}

pub(crate) fn is_component(path: &Path) -> bool {
    dialect(path).is_some() || is_mdx(path)
}

fn is_component_specifier(spec: &str) -> bool {
    let trimmed = spec.split(['?', '#']).next().unwrap_or(spec);
    is_component(Path::new(trimmed))
}

fn dialect(path: &Path) -> Option<Dialect> {
    match path.extension()?.to_str()? {
        "vue" => Some(Dialect::Vue),
        "astro" => Some(Dialect::Astro),
        "svelte" => Some(Dialect::Svelte),
        _ => None,
    }
}
