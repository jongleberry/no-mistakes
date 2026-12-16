use anyhow::Result;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use serde::Deserialize;
use std::path::Path;

mod links;
mod scan;
pub use scan::scan;

pub const RULE_ID: &str = "markdown-child-links";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub groups: Vec<Group>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Group {
    pub parents: Vec<String>,
    pub children: Vec<String>,
    pub require_whole_file: bool,
    pub count_canonical_html_list_items: bool,
}

pub struct CompiledGroup {
    parents: GlobMatcher,
    children: GlobMatcher,
    require_whole_file: bool,
    count_canonical_html_list_items: bool,
}

pub fn compile_groups(options: &Options) -> Result<Vec<CompiledGroup>> {
    options
        .groups
        .iter()
        .map(|group| {
            Ok(CompiledGroup {
                parents: GlobMatcher::new(&group.parents, &format!("{RULE_ID} parents"))?,
                children: GlobMatcher::new(&group.children, &format!("{RULE_ID} children"))?,
                require_whole_file: group.require_whole_file,
                count_canonical_html_list_items: group.count_canonical_html_list_items,
            })
        })
        .collect()
}

fn matches_group(matcher: &GlobMatcher, rel: &str) -> bool {
    !matcher.is_empty() && matcher.is_match(rel)
}

fn relative(root: &Path, path: &Path) -> String {
    relative_slash_path(root, path)
}

#[cfg(test)]
mod tests;
