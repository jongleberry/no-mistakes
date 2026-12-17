use super::{NoMistakesConfig, Options, Path};
use crate::codebase::rules::allow_audit::{is_literal_file, AllowAudit};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use std::collections::HashMap;

pub(super) struct AllowAudits {
    pub(super) components: AllowAudit,
    pub(super) files: AllowAudit,
    component_keys: Vec<String>,
    component_positions: HashMap<String, usize>,
    file_patterns: Vec<String>,
    file_matchers: Vec<super::GlobMatcher>,
}

impl AllowAudits {
    pub(super) fn new(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        sources: &SourceStore,
        opts: &Options,
        inferred: &crate::codebase::config::InferredRoots,
    ) -> Result<Self> {
        let component_option = option_name(rule, "allowComponents", "allow_components");
        let file_option = option_name(rule, "allowFiles", "allow_files");
        let components = AllowAudit::new_files_with_inferred(
            root,
            config,
            rule,
            Some(sources),
            component_option,
            opts.allow_components.len(),
            Some(inferred),
        );
        let files = AllowAudit::new_files_with_inferred(
            root,
            config,
            rule,
            Some(sources),
            file_option,
            opts.allow_files.len(),
            Some(inferred),
        );
        let component_keys = opts.allow_components.keys().cloned().collect::<Vec<_>>();
        let component_positions = component_keys
            .iter()
            .enumerate()
            .map(|(index, key)| (key.clone(), index))
            .collect();
        let file_patterns = opts.allow_files.keys().cloned().collect::<Vec<_>>();
        let file_matchers = file_patterns
            .iter()
            .map(|pattern| super::GlobMatcher::new(std::iter::once(pattern)))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            components,
            files,
            component_keys,
            component_positions,
            file_patterns,
            file_matchers,
        })
    }

    pub(super) fn component_index(&self, key: &str) -> Option<usize> {
        self.component_positions.get(key).copied()
    }

    pub(super) fn file_matches(&self, project_file: &str) -> Vec<usize> {
        self.file_matchers
            .iter()
            .enumerate()
            .filter_map(|(index, matcher)| matcher.is_match(project_file).then_some(index))
            .collect()
    }

    pub(super) fn mark_component(&self, index: usize) {
        self.components.usage.mark(index);
    }

    pub(super) fn mark_file(&self, index: usize) {
        self.files.usage.mark(index);
    }

    pub(super) fn component_key(&self, index: usize) -> String {
        self.component_keys[index].clone()
    }

    pub(super) fn file_pattern(&self, index: usize) -> String {
        self.file_patterns[index].clone()
    }


}

fn option_name<'a>(rule: &'a RuleDef, camel: &'a str, snake: &'a str) -> &'a str {
    if rule.options.get(camel).is_some() {
        camel
    } else {
        snake
    }
}

pub(super) fn selector_file(
    root: &Path,
    project_root: &Path,
    selector: &str,
    component: bool,
    include: &super::GlobMatcher,
    include_empty: bool,
    exclude: &super::GlobMatcher,
) -> String {
    let file = if component {
        selector
            .rsplit_once('#')
            .map_or(selector, |(file, _)| file)
    } else {
        selector
    };
    if is_literal_file(file) {
        let path = crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
            project_root,
            Path::new(file),
        ));
        let relative = relative_slash_path(project_root, &path);
        if (include_empty || include.is_match(&relative)) && !exclude.is_match(&relative) {
            return relative_slash_path(root, &path);
        }
    }
    String::new()
}
