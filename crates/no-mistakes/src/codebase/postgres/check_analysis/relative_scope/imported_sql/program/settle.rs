//! Settling imported names in a helper call's arguments against the exports
//! of their modules.

use super::frame::{embedded, Frame};
use crate::codebase::postgres::embedded::helpers::FragmentArg;
use crate::codebase::postgres::SiteArg;
use std::path::{Path, PathBuf};

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Frame<'_, '_, '_, R> {
    /// The argument with every [`SiteArg::Imported`] settled against the export
    /// of its module: a proven scalar binds, a fragment with known text is
    /// read, and anything the scan cannot prove stays hidden so the helper
    /// refuses the text instead of binding a lock away.
    pub(super) fn resolve_imported(&mut self, arg: &SiteArg) -> SiteArg {
        match arg {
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
            SiteArg::ImportedCall { local, args } => self.settle_imported_call(local, args),
            SiteArg::Object(props) => SiteArg::Object(self.settle_props(props)),
            SiteArg::OpenObject(props) => SiteArg::OpenObject(self.settle_props(props)),
            SiteArg::Array(items) => SiteArg::Array(
                items
                    .iter()
                    .map(|item| self.resolve_imported(item))
                    .collect(),
            ),
            SiteArg::Choice(items) => SiteArg::Choice(
                items
                    .iter()
                    .map(|item| self.resolve_imported(item))
                    .collect(),
            ),
            _ => arg.clone(),
        }
    }

    fn settle_props(&mut self, props: &[(String, SiteArg)]) -> Vec<(String, SiteArg)> {
        props
            .iter()
            .map(|(key, value)| (key.clone(), self.resolve_imported(value)))
            .collect()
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
            Some(constant) if constant.fragment => {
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
            .is_none_or(|constant| !constant.fragment)
    }
}

/// Conditional arm multiplication is the same-file helper case. A helper
/// across a module boundary keeps the established unresolved reading instead
/// of multiplying its call shapes here.
pub(super) fn collapse_choices(arg: &SiteArg) -> SiteArg {
    match arg {
        SiteArg::Choice(_) => SiteArg::Hidden,
        SiteArg::Object(props) => SiteArg::Object(
            props
                .iter()
                .map(|(key, value)| (key.clone(), collapse_choices(value)))
                .collect(),
        ),
        SiteArg::OpenObject(props) => SiteArg::OpenObject(
            props
                .iter()
                .map(|(key, value)| (key.clone(), collapse_choices(value)))
                .collect(),
        ),
        SiteArg::Array(items) => SiteArg::Array(items.iter().map(collapse_choices).collect()),
        _ => arg.clone(),
    }
}

pub(super) fn data(arg: &SiteArg) -> bool {
    match arg {
        SiteArg::Object(props) => props.iter().all(|(_, value)| data(value)),
        SiteArg::Array(items) => items.iter().all(data),
        SiteArg::ProvenScalar
        | SiteArg::Literal(_)
        | SiteArg::Bool(_)
        | SiteArg::Null
        | SiteArg::Undefined => true,
        _ => false,
    }
}
