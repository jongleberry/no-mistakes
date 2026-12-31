use super::super::patterns;
use super::{default_include, Options};
use crate::integration_tests::types::AnyFolder;

impl Options {
    /// The patterns below every folder, for a config whose `root` can be any folder.
    /// For a `root` that is proven, there are none.
    pub(in crate::integration_tests::test_config::vitest) fn any_folder(&self) -> AnyFolder {
        if !self.unread_root && !self.can_hide_root() {
            return AnyFolder {
                runtime_include: self.include_gap.runtime,
                ..Default::default()
            };
        }
        let replaced = self.hidden_fields && self.replaced_fields;
        let mut include = self.include.clone().unwrap_or_default();
        if self.include_gap.unread || replaced || self.include.is_none() {
            include.extend(default_include());
        }
        let mut include = patterns::expand(&include)
            .iter()
            .filter_map(|pattern| below_any_folder(pattern))
            .collect::<Vec<_>>();
        include.sort();
        include.dedup();
        // `legacy/**` leaves out one folder below the real root. `**/legacy/**` leaves
        // out that name wherever the root is.
        let exclude = self.exclude.iter().flatten();
        let exclude = exclude.filter(|pattern| pattern.starts_with("**/"));
        AnyFolder {
            runtime_include: self.include_gap.runtime,
            include,
            exclude: patterns::expand(exclude),
            displaced_defaults: Vec::new(),
        }
    }
}

/// `../checks/*.ts` can start at every folder too, because the root can be deeper.
fn below_any_folder(pattern: &str) -> Option<String> {
    let mut rest = pattern;
    while let Some(next) = rest.strip_prefix("./").or_else(|| rest.strip_prefix("../")) {
        rest = next;
    }
    match rest {
        absolute if absolute.starts_with('/') => None,
        anywhere if anywhere.starts_with("**/") => Some(anywhere.to_owned()),
        nested => Some(format!("**/{nested}")),
    }
}
