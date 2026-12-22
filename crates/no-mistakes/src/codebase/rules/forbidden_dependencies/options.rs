use crate::codebase::dependencies::RelationshipArg;

#[derive(Debug, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(in crate::codebase::rules) struct Options {
    pub roots: Vec<String>,
    pub exclude_roots: Vec<String>,
    pub forbidden_modules: Vec<String>,
    pub forbidden_files: Vec<String>,
    pub relationships: Vec<RelationshipArg>,
    pub include_type_imports: bool,
    pub(super) exceptions: Vec<Exception>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            roots: Vec::new(),
            exclude_roots: Vec::new(),
            forbidden_modules: Vec::new(),
            forbidden_files: Vec::new(),
            relationships: Vec::new(),
            include_type_imports: true,
            exceptions: Vec::new(),
        }
    }
}

#[derive(Debug, serde::Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Exception {
    pub roots: Vec<String>,
    pub allowed_files: Vec<String>,
}
