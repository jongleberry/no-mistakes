use super::{ArgBlock, ArgumentText, Cause, CauseKind, PathOrigin, ResolvedCallSite};

pub(in super::super::super) fn caller_cause(
    caller: &ResolvedCallSite,
    block: ArgBlock,
    text: Option<&ArgumentText>,
) -> Cause {
    let kind = match block {
        ArgBlock::GlobSyntax => CauseKind::GlobSyntax,
        ArgBlock::GlobSuffix => CauseKind::GlobSuffix,
        ArgBlock::Live => CauseKind::LivePath,
        ArgBlock::Omitted => CauseKind::OmittedArgument,
        ArgBlock::Variable => CauseKind::UnprovenVariable,
        ArgBlock::Forwarded => CauseKind::ForwardedParameter,
    };
    Cause::new(
        kind,
        caller.file.to_path_buf(),
        text.map_or(caller.line, |argument| argument.line),
        text.map_or("", |argument| argument.text.as_str()),
    )
    .with_property(text.and_then(|argument| argument.property.clone()))
}

pub(in super::super) fn not_named(site: &ResolvedCallSite, origin: &PathOrigin) -> Cause {
    Cause::new(
        CauseKind::NotNamedFunction,
        site.file.to_path_buf(),
        origin.owner_line.unwrap_or(1),
        "",
    )
}
