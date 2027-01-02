/// Runtime choices for one Vitest project. An opaque list can enable any
/// export key, including one nested under another custom condition.
#[derive(Clone, Debug, Default)]
pub struct VitestConditions {
    pub names: Vec<String>,
    pub browser: Option<bool>,
    pub unknown: bool,
}

impl VitestConditions {
    pub fn set_environment(&mut self, name: Option<&str>) {
        match name {
            // DOM emulators still resolve modules in Node. Only browser.enabled
            // switches the project to the browser provider.
            Some("node" | "edge-runtime" | "jsdom" | "happy-dom") => {}
            _ => self.unknown = true,
        }
    }

    pub fn merged(mut self, other: Self) -> Self {
        self.names.extend(other.names);
        self.browser = other.browser.or(self.browser);
        self.unknown |= other.unknown;
        self
    }
}

/// Location of an explicit Vitest alias setting that could not be read statically.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnreadVitestAlias {
    pub path: std::path::PathBuf,
    pub line: u32,
    pub offset: u32,
    pub field: &'static str,
}

/// Runner facts that determine whether a workspace entry can execute.
#[derive(Debug, Clone, Default)]
pub enum RuntimeAliases {
    #[default]
    Absent,
    Vite(Vec<(String, String)>),
    Unknown,
}

/// The written Jest environment inputs of one project, kept separate so a
/// per-file `@jest-environment` docblock can merge over them later.
#[derive(Clone, Debug, Default)]
pub struct JestEnvironmentSettings {
    pub environment: JestEnvironmentSetting,
    pub custom_conditions: JestCustomExportConditions,
}

#[derive(Clone, Debug, Default)]
pub enum JestEnvironmentSetting {
    #[default]
    Node,
    Jsdom,
    Unknown,
}

#[derive(Clone, Debug, Default)]
pub enum JestCustomExportConditions {
    #[default]
    Absent,
    Known(Vec<String>),
    Unknown,
}
