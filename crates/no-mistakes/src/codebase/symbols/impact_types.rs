#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureImpactReport {
    #[serde(flatten)]
    pub(crate) selection: crate::codebase::queries::lang_refs::rust_selection::Selection,
    pub(crate) roots: Vec<String>,
    pub(crate) symbol: String,
    pub(crate) definition: SymbolLocation,
    pub(crate) exports: Vec<SymbolLocation>,
    pub(crate) production_callers: Vec<CallerEntry>,
    pub(crate) test_callers: Vec<CallerEntry>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) affected_imports: BTreeSet<String>,
    pub(crate) suggested_tests: Vec<TestSuggestion>,
    pub(crate) warnings: Vec<ImpactWarning>,
    pub(crate) unanalyzed: Vec<UnanalyzedFile>,
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SymbolLocation {
    pub(crate) file: String,
    pub(crate) symbol: String,
    pub(crate) line: u32,
    pub(crate) kind: &'static str,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CallerEntry {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) possible: bool,
    pub(crate) file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) symbol: Option<String>,
    pub(crate) depth: usize,
    pub(crate) via: Vec<&'static str>,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TestSuggestion {
    pub(crate) file: String,
    pub(crate) depth: usize,
    pub(crate) via: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImpactWarning {
    pub(crate) r#type: &'static str,
    pub(crate) message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UnanalyzedFile {
    pub(crate) file: String,
    pub(crate) reason: String,
}
