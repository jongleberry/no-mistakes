use super::finding;
use super::keys::Keys;
use super::spec::{
    extends_specs, is_package_specifier, MAX_EXTENDS_DEPTH, MAX_EXTENDS_OCCURRENCES,
};
use crate::structured_config_policy::paths::canonical_path_in_canonical_root;
use crate::structured_config_policy::ValueAssertion;
use no_mistakes_rule_kernel::file_diagnostics::ClassifiedInputFindings;
use no_mistakes_rule_kernel::paths::normalize_path;
use no_mistakes_rule_kernel::{paths::relative_slash_path, source_access::RuleSources};
use serde_yaml::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod cache;
pub(in crate::structured_config_policy) use cache::ParsedAncestorCache;

pub(super) struct Nested<'a> {
    pub(super) path: &'a Path,
    pub(super) rel: &'a str,
    pub(super) value: &'a Value,
}

pub(super) struct Ancestor {
    pub(super) path: PathBuf,
    pub(super) rel: String,
    pub(super) value: Arc<Value>,
}

struct Walk<'a, S> {
    root: &'a Path,
    nested_rel: &'a str,
    sources: &'a S,
    assertion: &'a ValueAssertion,
    keys: &'a Keys<'a>,
    stack: Vec<PathBuf>,
    occurrences: usize,
    max_occurrences: usize,
    traversal_exhausted: bool,
    parsed_ancestors: &'a mut ParsedAncestorCache,
    ancestors: Vec<Ancestor>,
    result: &'a mut ClassifiedInputFindings,
}

pub(super) fn collect_ancestors(
    root: &Path,
    nested: Nested<'_>,
    sources: &impl RuleSources,
    assertion: &ValueAssertion,
    keys: &Keys<'_>,
    result: &mut ClassifiedInputFindings,
    parsed_ancestors: &mut ParsedAncestorCache,
) -> Vec<Ancestor> {
    let mut walk = Walk {
        root,
        nested_rel: nested.rel,
        sources,
        assertion,
        keys,
        stack: vec![nested.path.to_path_buf()],
        occurrences: 0,
        max_occurrences: MAX_EXTENDS_OCCURRENCES,
        traversal_exhausted: false,
        parsed_ancestors,
        ancestors: Vec::new(),
        result,
    };
    walk.visit(nested.path, nested.value);
    walk.ancestors
}

impl<S: no_mistakes_rule_kernel::source_access::RuleSources> Walk<'_, S> {
    fn visit(&mut self, from_path: &Path, from_value: &Value) {
        let from_dir = from_path.parent().unwrap_or(from_path);
        for spec in self.extends(from_value) {
            self.follow(from_dir, spec);
        }
    }

    fn extends<'b>(&mut self, value: &'b Value) -> Vec<&'b str> {
        match extends_specs(value, self.keys.extends) {
            Ok(specs) => specs,
            Err(detail) => {
                self.invalid_extends(detail);
                Vec::new()
            }
        }
    }

    fn invalid_extends(&mut self, detail: &str) {
        self.result.findings.push(finding(
            self.nested_rel,
            self.assertion,
            format!(
                "{}: ancestor-override-subset extends {detail}",
                self.nested_rel
            ),
        ));
    }

    fn follow(&mut self, from_dir: &Path, spec: &str) {
        if is_package_specifier(spec) {
            return;
        }
        if self.traversal_exhausted {
            return;
        }
        if self.occurrences >= self.max_occurrences {
            self.traversal_exhausted = true;
            self.result.findings.push(finding(
                self.nested_rel,
                self.assertion,
                format!(
                    "{}: ancestor-override-subset extends traversal exceeds the maximum of {} occurrences",
                    self.nested_rel, self.max_occurrences
                ),
            ));
            return;
        }
        self.occurrences += 1;
        let resolved = normalize_path(&from_dir.join(spec));
        if !resolved.exists() {
            self.result.findings.push(finding(
                self.nested_rel,
                self.assertion,
                format!(
                    "{}: ancestor-override-subset `{spec}` is missing",
                    self.nested_rel
                ),
            ));
            return;
        }
        let Some(resolved) = canonical_path_in_canonical_root(self.root, &resolved) else {
            self.result.findings.push(finding(
                self.nested_rel,
                self.assertion,
                format!(
                    "{}: ancestor-override-subset `{spec}` is outside the repository root",
                    self.nested_rel
                ),
            ));
            return;
        };
        if self.stack.len() >= MAX_EXTENDS_DEPTH {
            self.result.findings.push(finding(
                self.nested_rel,
                self.assertion,
                format!(
                    "{}: ancestor-override-subset extends chain exceeds the maximum depth of {MAX_EXTENDS_DEPTH}",
                    self.nested_rel
                ),
            ));
            return;
        }
        if self.stack.iter().any(|path| path == &resolved) {
            self.result.findings.push(finding(
                self.nested_rel,
                self.assertion,
                format!(
                    "{}: ancestor-override-subset extends cycle through `{spec}`",
                    self.nested_rel
                ),
            ));
            return;
        }
        let Some(value) = self.load(spec, &resolved) else {
            return;
        };
        self.stack.push(resolved.clone());
        self.visit(&resolved, &value);
        self.stack.pop();
        self.ancestors.push(Ancestor {
            rel: relative_slash_path(self.root, &resolved),
            path: resolved,
            value,
        });
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod traversal_tests;
