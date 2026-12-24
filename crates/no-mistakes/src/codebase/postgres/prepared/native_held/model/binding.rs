//! What a new binding holds.
use super::StmtIr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum BindingKind {
    Pool,
    NonPool,
    Unknown,
}

pub(in super::super) fn push_binding_fallback(
    target: Option<String>,
    kind: BindingKind,
    out: &mut Vec<StmtIr>,
) {
    if let Some(binding) = target {
        let stmt = match kind {
            BindingKind::Pool => StmtIr::OpaquePool { binding },
            BindingKind::NonPool => StmtIr::NonPool { binding },
            BindingKind::Unknown => StmtIr::Clobber { binding },
        };
        out.push(stmt);
    }
}
