use std::path::{Path, PathBuf};
mod cause_text;
pub const GLOB_FIX: &str = r#"pass the fixture directory as a literal `cwd` with a relative pattern, for example `globSync("*.json", { cwd: join(__dirname, "fixtures") })`"#;
#[derive(Clone)]
pub struct Cause {
    pub kind: CauseKind,
    pub file: PathBuf,
    pub line: u32,
    pub expression: String,
    pub property: Option<String>,
    /// Blockers after the one named in the message.
    pub extra: u32,
    /// Test-root path that reaches an unread module, when one is known.
    pub reached: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CauseKind {
    LivePath,
    LinkedDirectory,
    ModulePattern,
    OmittedArgument,
    UnprovenVariable,
    ForwardedParameter,
    GlobSyntax,
    GlobSuffix,
    NamespaceImport,
    DefaultImport,
    DynamicImport,
    RequireImport,
    ViMock,
    NonDirectReference,
    NotNamedFunction,
    ReassignedParameter,
    NoCaller,
    ClimbsOut,
    UnresolvedSetup,
    UnreadModule,
    /// Vitest config could not be read, or no project matches the selected tests.
    UnreadableConfig,
    /// The function site is a self-recursive inner helper, not an unread module.
    RecursiveHelper,
    /// No proven caller, and no unread module, at the function site.
    CallersNotProven,
}

impl Cause {
    pub fn new(kind: CauseKind, file: PathBuf, line: u32, expression: impl Into<String>) -> Self {
        Self {
            kind,
            file,
            line,
            expression: expression.into(),
            property: None,
            extra: 0,
            reached: String::new(),
        }
    }

    pub fn with_property(mut self, property: Option<String>) -> Self {
        self.property = property;
        self
    }

    pub fn with_extra(mut self, extra: u32) -> Self {
        self.extra = extra;
        self
    }

    pub fn with_reached(mut self, reached: impl Into<String>) -> Self {
        self.reached = reached.into();
        self
    }

    pub fn detail(&self, root: &Path) -> String {
        cause_text::detail(self, root)
    }

    pub fn fix(&self) -> &'static str {
        cause_text::fix(self.kind)
    }
}

pub fn kind_of(kind: no_mistakes_ts_facts::module_facts::arguments::RouteKind) -> CauseKind {
    use no_mistakes_ts_facts::module_facts::arguments::RouteKind;
    match kind {
        RouteKind::Namespace => CauseKind::NamespaceImport,
        RouteKind::Default => CauseKind::DefaultImport,
        RouteKind::Dynamic => CauseKind::DynamicImport,
        RouteKind::Require | RouteKind::ViImport => CauseKind::RequireImport,
        RouteKind::ViMock => CauseKind::ViMock,
        RouteKind::NonDirect => CauseKind::NonDirectReference,
    }
}
