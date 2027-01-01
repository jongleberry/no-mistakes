use crate::codebase::dotnet::types::{CopyAction, CopyPattern};

impl CopyPattern {
    // SDK default items precede the project's Update and Remove operations.
    // Keep the glob even with no live matches so deletions use the same rules.
    pub(in crate::codebase::dotnet) fn resource_defaults<'a>(
        property: impl Fn(&str) -> Option<&'a str>,
    ) -> Vec<Self> {
        if ["EnableDefaultItems", "EnableDefaultEmbeddedResourceItems"]
            .iter()
            .any(|key| property(key).is_some_and(|v| v.trim().eq_ignore_ascii_case("false")))
        {
            return Vec::new();
        }
        // bin and obj are relative to this project. Nested project folders
        // are not boundaries for the SDK's recursive resource glob.
        let excludes = property("DefaultItemExcludes").unwrap_or_default();
        vec![Self {
            kind: "EmbeddedResource",
            action: CopyAction::Include { copies: true },
            paths: "**/*.resx".into(),
            exclude: Some(format!("bin/**;obj/**;**/.*/**;{excludes}")),
        }]
    }
}

#[derive(Default)]
pub(super) struct Resources {
    pub(super) sdk: bool,
    pub(super) copies_only: bool,
    pub(super) evaluated: Option<Vec<CopyPattern>>,
    pub(super) targets: Vec<CopyPattern>,
}

impl super::Items<'_> {
    pub(super) fn add_resource_defaults(&mut self) {
        if !self.metadata.resources.sdk {
            return;
        }
        let defaults = self.metadata.resources.evaluated.take().unwrap_or_else(|| {
            CopyPattern::resource_defaults(|key| {
                self.properties
                    .get(&key.to_ascii_lowercase())
                    .map(String::as_str)
            })
        });
        self.metadata.copy_patterns.extend(defaults);
    }
}
