#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::integration_tests::test_config) enum AliasFind {
    Prefix(String),
    Regex(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::integration_tests::test_config) struct AliasEntry {
    pub(in crate::integration_tests::test_config) find: AliasFind,
    pub(in crate::integration_tests::test_config) target: String,
    pub(in crate::integration_tests::test_config) resource_site:
        Option<crate::integration_tests::types::AliasResourceSite>,
}

#[derive(Default, Clone)]
pub(in crate::integration_tests::test_config) struct VitestAliases {
    pub(in crate::integration_tests::test_config) runtime: RuntimeAliases,
    pub(in crate::integration_tests::test_config) entries: Vec<AliasEntry>,
}

impl VitestAliases {
    pub(in crate::integration_tests::test_config) fn empty_vite() -> Self {
        Self {
            runtime: RuntimeAliases::Vite(Vec::new()),
            entries: Vec::new(),
        }
    }

    pub(in crate::integration_tests::test_config) fn unknown() -> Self {
        Self {
            runtime: RuntimeAliases::Unknown,
            entries: Vec::new(),
        }
    }

    pub(in crate::integration_tests::test_config) fn is_absent(&self) -> bool {
        matches!(self.runtime, RuntimeAliases::Absent) && self.entries.is_empty()
    }
}

// First match wins. Put test aliases before resolve aliases and later mergeConfig parts first.
pub(super) fn combined_aliases(
    preferred: RuntimeAliases,
    fallback: RuntimeAliases,
) -> RuntimeAliases {
    use RuntimeAliases::{Absent, Unknown, Vite};
    match (preferred, fallback) {
        (Unknown, _) | (_, Unknown) => Unknown,
        (Absent, aliases) | (aliases, Absent) => aliases,
        (Vite(mut aliases), Vite(other)) => {
            aliases.extend(other);
            Vite(aliases)
        }
    }
}

pub(in crate::integration_tests::test_config) fn combined_vitest_aliases(
    mut preferred: VitestAliases,
    fallback: VitestAliases,
) -> VitestAliases {
    preferred.entries.extend(fallback.entries);
    VitestAliases {
        runtime: combined_aliases(preferred.runtime, fallback.runtime),
        entries: preferred.entries,
    }
}
