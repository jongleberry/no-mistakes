use super::{filter_bindings, BTreeMap, Expression, Mutation, Program, Writes};

pub(crate) enum Selection<'a> {
    Profile(&'a str),
    Mount,
}

/// A wrapper call does not prove a mount. Only direct writes to the
/// object, its basePath or an unknown property can invalidate this read.
pub fn exclude_config_writes<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) -> Option<u32> {
    use oxc_span::GetSpan;
    let result = filter_bindings(
        program,
        bindings,
        false,
        Some(Selection::Mount),
        None,
        |_, written| written,
    );
    if result.lost != Some(Mutation::Write) {
        return None;
    }
    Some(
        super::super::ast_nav::export_expression(program)?
            .span()
            .start,
    )
}

pub(super) fn filter<'a>(
    writes: &mut Writes<'_, '_>,
    selection: Option<Selection<'a>>,
) -> Option<&'a str> {
    match selection {
        Some(Selection::Profile(name)) => Some(name),
        Some(Selection::Mount) => {
            writes.pending.retain(
                |(target, _)| !matches!(target.path.first(), Some(Some(key)) if key != "basePath"),
            );
            None
        }
        None => None,
    }
}
