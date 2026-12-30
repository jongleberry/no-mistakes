use crate::codebase::ts_source::facts::TsFactMap;
use std::path::{Path, PathBuf};
use swc_next_markup_parser::Dialect;

mod expand;
mod mdx;
mod script;
pub(crate) use expand::{expand, expand_missing_with_resolver};
pub(crate) use script::script;

pub(crate) struct ComponentExpansion {
    pub(crate) extra: TsFactMap,
    pub(crate) gaps: Vec<(PathBuf, String)>,
}

pub(crate) fn record_expansion_gaps(facts: &mut TsFactMap, gaps: Vec<(PathBuf, String)>) {
    for (path, message) in gaps {
        if let Some(file_facts) = facts.get_mut(&path) {
            file_facts.component_resource_gap.get_or_insert(message);
        }
    }
}

fn workspace_gap_message(spec: &str) -> String {
    format!("workspace component import could not be resolved inside the repository: {spec}")
}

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
