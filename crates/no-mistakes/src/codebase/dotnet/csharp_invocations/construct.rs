use super::resolve::FileResolveCtx;
use super::resolve_helpers::{split_external_target, RepoDeclLookup, TargetPair};
use super::types::CSharpInvocation;
use std::path::PathBuf;

impl FileResolveCtx<'_> {
    pub(super) fn resolve_construct(
        &self,
        inv: &CSharpInvocation,
        type_name: &str,
    ) -> Result<TargetPair, &'static str> {
        let fq = self
            .resolve_type_fq(inv, type_name)
            .ok_or("ambiguous construction type")?;
        match self.lookup_repo_decl(&format!("{fq}..ctor"), inv) {
            RepoDeclLookup::Found(found) => return Ok(found),
            RepoDeclLookup::Unknown(reason) => return Err(reason),
            RepoDeclLookup::NotFound => {}
        }
        if let Some(files) = self.types_by_fq.get(&fq) {
            let visible: Vec<&PathBuf> = files.iter().filter(|f| self.is_visible(f, &fq)).collect();
            return match visible.as_slice() {
                [only] => Ok(self.repo_target(only, &fq)),
                [] if fq.contains('.') => Ok(split_external_target(&fq)),
                _ => Err("no unique declaration in scope"),
            };
        }
        if fq.contains('.') {
            return Ok(split_external_target(&fq));
        }
        Err("no unique declaration in scope")
    }
}
