use super::{programs::SameFile, provenance::RecoveredSql, LocalFunctions};
use crate::embedded::helpers::{
    program::exec::{run_with_lists, Ret},
    sentinel, SiteArg,
};

impl LocalFunctions {
    pub(crate) fn identifier_clauses(&self, name: &str, args: &[SiteArg]) -> Option<Vec<String>> {
        Some(
            self.identifier_clause_values(name, args, None)?
                .into_iter()
                .map(|(text, _)| text)
                .collect(),
        )
    }
    pub(crate) fn identifier_clause_values(
        &self,
        name: &str,
        args: &[SiteArg],
        projection: Option<&crate::embedded::helpers::program::Lists>,
    ) -> Option<Vec<(String, Option<RecoveredSql>)>> {
        if let Some(values) = self.guarded_identifiers.get(name) {
            return Some(values.iter().map(|text| (text.clone(), None)).collect());
        }
        let program = self.programs.get(name).cloned()?;
        let call = |strict| {
            let mut callees = SameFile {
                programs: &self.programs,
                silent: &self.silent,
                depth: 0,
            };
            let lists = projection.unwrap_or(&program.lists);
            run_with_lists(&program, args, None, &mut callees, strict, lists)
        };
        let mut values: Vec<(String, Option<RecoveredSql>)> = Vec::new();
        for outcome in call(true).or_else(|| call(false))? {
            let Ret::Str(text, provenance) = outcome.ret else {
                return None;
            };
            if text.contains('\0') || sentinel::contains(&text) {
                return None;
            }
            if !values.iter().any(|(old, _)| old == &text) {
                values.push((text, provenance));
            }
        }
        (!values.is_empty()).then_some(values)
    }
}
