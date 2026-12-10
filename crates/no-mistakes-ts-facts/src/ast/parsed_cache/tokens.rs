use super::{ParseMode, ParsedProgramCache};
use crate::ast::Token;
use oxc_ast::ast::Program;
use std::path::Path;

impl ParsedProgramCache {
    pub(in crate::ast) fn project_tokens<T>(
        &self,
        path: &Path,
        program: &Program<'_>,
        project: impl FnOnce(&[Token]) -> T,
    ) -> Option<T> {
        let path = self.interned_lookup(&crate::path_norm::normalize_path(path))?;
        let entries = self.entries.borrow();
        let cached = [
            ParseMode::Standard,
            ParseMode::WithTopLevelReturn,
            ParseMode::LegacySymbols,
        ]
        .into_iter()
        .filter_map(|mode| entries.get(&(path.clone(), mode)))
        .filter_map(|result| result.as_ref().ok())
        .find(|cached| {
            let parsed = cached.borrow_dependent();
            std::ptr::eq(&parsed.program, program)
        })?;
        cached
            .borrow_dependent()
            .tokens
            .as_ref()
            .map(|tokens| project(tokens.as_slice()))
    }
}
