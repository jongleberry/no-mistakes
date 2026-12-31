//! Settling imported names in a helper call's arguments against the exports
//! of their modules.

use super::frame::{embedded, Frame};
use crate::codebase::postgres::embedded::helpers::{split::with_origin_entry, FragmentArg};
use crate::codebase::postgres::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::codebase::postgres::SiteArg;
use std::path::{Path, PathBuf};

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Frame<'_, '_, '_, R> {
    pub(super) fn resolve_imports(
        &mut self,
        args: &[SiteArg],
        collapse: bool,
    ) -> Option<Vec<SiteArg>> {
        let mut valid = true;
        let args = SiteArg::resolve_imports_with(args, collapse, |arg, resolved| match arg {
            SiteArg::AfterRead(read) => {
                let file = self.file.clone();
                let reader =
                    self.shared
                        .find(&file, &read.0, None)
                        .is_some_and(|(origin, local)| {
                            embedded(self.shared, self.options, &origin)
                                .and_then(|facts| facts.exported_programs.get(&local))
                                .is_some_and(|program| program.projects_sql_fields())
                        });
                if reader {
                    resolved[0].clone()
                } else {
                    SiteArg::Hidden
                }
            }
            SiteArg::CallResults(names) => {
                let file = self.file.clone();
                if names.iter().any(|call| self.independent_field(&file, call))
                    || names
                        .iter()
                        .all(|call| self.lookup_data(&file, &call.name, call.member.as_deref(), 0))
                {
                    SiteArg::ProvenScalar
                } else {
                    // An unresolved return may be SQL even if a helper
                    // could bind a hidden argument without reading it.
                    valid = false;
                    SiteArg::Hidden
                }
            }
            SiteArg::WrittenImports(names) => {
                if names
                    .iter()
                    .all(|name| matches!(self.settle_import(name), SiteArg::ProvenScalar))
                {
                    SiteArg::ProvenScalar
                } else {
                    SiteArg::Hidden
                }
            }
            SiteArg::Imported(name) => self.settle_import(name),
            SiteArg::ImportedCall(call) => self.settle_imported_call(&call.0, &call.1, resolved),
            _ => unreachable!("only imports require a module lookup"),
        });
        valid.then_some(args)
    }

    fn settle_import(&mut self, name: &str) -> SiteArg {
        let file = self.file.clone();
        let Some((origin, local)) = self.shared.find(&file, name, None) else {
            return SiteArg::Scalar;
        };
        if origin == file {
            return SiteArg::Scalar;
        }
        let Some(embedded) = embedded(self.shared, self.options, &origin) else {
            return SiteArg::Scalar;
        };
        match embedded.exported_constants.get(&local) {
            Some(constant) if self.shared.may_be_fragment(self.options, &origin, constant) => {
                if constant.sql.sql.is_empty()
                    || crate::codebase::postgres::embedded::helpers::sentinel::contains(
                        &constant.sql.sql,
                    )
                {
                    SiteArg::Hidden
                } else {
                    let sql =
                        crate::codebase::postgres::embedded::helpers::split::with_origin_entry(
                            constant.sql.clone(),
                        )
                        .with_source_file(&origin);
                    SiteArg::Fragment(FragmentArg(Box::new(sql)))
                }
            }
            Some(_) => SiteArg::ProvenScalar,
            None => SiteArg::Scalar,
        }
    }

    /// The exported SQL text a free constant name or namespace member reads.
    pub(super) fn exported_constant_fragment(
        &mut self,
        name: &str,
        member: Option<&str>,
    ) -> Option<RecoveredSql> {
        let file = self.file.clone();
        let namespace = self.shared.files.get(&file).is_some_and(|facts| {
            facts.ts.imported_bindings.iter().any(|binding| {
                binding.local == name
                    && !binding.is_type_only
                    && binding.kind
                        == crate::codebase::dependencies::extract::ImportedBindingKind::Namespace
            })
        });
        if namespace != member.is_some() {
            return None;
        }
        let (origin, local) = self.shared.find(&file, name, member)?;
        if origin == file {
            return None;
        }
        let embedded = embedded(self.shared, self.options, &origin)?;
        let constant = embedded.exported_constants.get(&local)?;
        if !constant.fragment
            || constant.sql.sql.is_empty()
            || crate::codebase::postgres::embedded::helpers::sentinel::contains(&constant.sql.sql)
        {
            return None;
        }
        Some(with_origin_entry(constant.sql.clone()).with_source_file(&origin))
    }

    pub(super) fn constant_is_scalar(&mut self, name: &str, member: Option<&str>) -> bool {
        let file = self.file.clone();
        // A member selects an export only through a namespace import. A named
        // import already is the export; its own properties are reads of it.
        let namespace = self.shared.files.get(&file).is_some_and(|facts| {
            facts.ts.imported_bindings.iter().any(|binding| {
                binding.local == name
                    && !binding.is_type_only
                    && binding.kind
                        == crate::codebase::dependencies::extract::ImportedBindingKind::Namespace
            })
        });
        if namespace && member.is_none() {
            // The namespace object itself is no scalar: each member answers
            // for itself through `scalar_member_constant`. Treating it as one
            // would bind a fragment it re-exports as a plain value.
            return false;
        }
        let member = member.filter(|_| namespace);
        let Some((origin, local)) = self.shared.find(&file, name, member) else {
            return true;
        };
        if origin == file {
            return false;
        }
        let Some(embedded) = embedded(self.shared, self.options, &origin) else {
            return true;
        };
        embedded
            .exported_constants
            .get(&local)
            .is_none_or(|constant| !self.shared.may_be_fragment(self.options, &origin, constant))
    }
}
