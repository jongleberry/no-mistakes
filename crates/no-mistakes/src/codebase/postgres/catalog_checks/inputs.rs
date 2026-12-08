use super::*;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub struct CatalogCheckRequest<'a> {
    pub connection_env: Option<&'a str>,
    pub conflicts: Option<CatalogConflicts>,
    pub treatment: Option<CatalogConflictTreatment>,
}

pub struct CatalogCheckInputs<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub facts: &'a CheckFactMap,
    pub files: &'a [std::path::PathBuf],
    pub sources: &'a SourceStore,
    pub request: CatalogCheckRequest<'a>,
}

pub struct CatalogCheckProjection {
    pub config: NoMistakesConfig,
    pub facts: CheckFactMap,
    pub alternate: Option<(NoMistakesConfig, CheckFactMap)>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub findings: Vec<RuleFinding>,
}
