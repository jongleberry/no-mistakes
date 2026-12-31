/// Legacy manifest fields TypeScript reads. The workspace `entry` remains the
/// runtime/test-runner projection and intentionally keeps `module` priority.
#[derive(Debug, Clone, Default)]
pub struct TypeScriptPackageManifest {
    pub main: Option<String>,
    /// Exact inventory membership matters even for extensionless files that
    /// TypeScript cannot load and a separate module entry would shadow.
    pub main_missing: bool,
    /// Legacy entry selected when generated output is outside the resolver's file set.
    pub unbuilt_entry: Option<PathBuf>,
    pub types: Option<String>,
}

pub type TypeScriptEntryMap = std::collections::BTreeMap<PathBuf, TypeScriptPackageManifest>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeScriptResolutionMode {
    Unconfigured,
    Bundler,
    Node16,
    NodeNext,
    Node10,
    Classic,
}

impl TypeScriptResolutionMode {
    pub fn from_config(mode: Option<&str>) -> Self {
        let Some(mode) = mode else {
            return Self::Unconfigured;
        };
        match mode.to_ascii_lowercase().as_str() {
            "node" | "node10" => Self::Node10,
            "node16" | "node18" | "node20" => Self::Node16,
            "nodenext" => Self::NodeNext,
            "classic" => Self::Classic,
            _ => Self::Bundler,
        }
    }

    fn uses_exports(self) -> bool {
        matches!(self, Self::Bundler | Self::Node16 | Self::NodeNext)
    }

    fn node_condition(self) -> bool {
        matches!(self, Self::Node16 | Self::NodeNext)
    }
}

impl IndexedWorkspaceMap {
    /// A module-only entry or an exports subpath is not a legacy package main.
    pub fn uses_unbuilt_legacy_entry(&self, specifier: &str, entry: &Path) -> bool {
        self.package_by_name(specifier)
            .filter(|package| package.exports.is_none())
            .and_then(|package| self.typescript_entries.get(&package.dir))
            .is_some_and(|manifest| {
                manifest.main_missing || manifest.unbuilt_entry.as_deref() == Some(entry)
            })
    }
}
