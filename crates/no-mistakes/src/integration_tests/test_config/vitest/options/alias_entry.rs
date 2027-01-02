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
