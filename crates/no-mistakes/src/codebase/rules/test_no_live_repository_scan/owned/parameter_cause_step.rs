//! One caller of a parameter root: seed, block, or follow that caller's parameter.
use super::super::cause::{Cause, CauseKind};
use super::super::parameters::{
    argument_missing_member, argument_omitted, argument_path, argument_present, argument_text,
    member_projection_requirement, plain_parameter, unproven_argument, Parameter,
};
use super::super::{path_provenance, Owners};
use super::Step;
use crate::codebase::dependencies::graph::{ResolvedCallSite, TsFactLookup};
use crate::codebase::rules::test_no_live_repository_scan::provenance::{
    classify_path, missing_block, ArgBlock, Verdict,
};
use crate::codebase::ts_source::module_facts::arguments::{
    ArgumentText, PathAnchor, PathOrigin, PathProvenance,
};

impl Owners<'_> {
    pub(in super::super) fn caller_steps(
        &self,
        caller: &ResolvedCallSite,
        parameter: Parameter<'_>,
        facts: &dyn TsFactLookup,
        fixture_dirs: &[&str],
    ) -> Vec<Step> {
        let Parameter {
            linked,
            index,
            member,
            default,
            relative,
            parents,
            require_scalar,
            glob: glob_site,
            require_exact,
            suffix,
        } = parameter;
        let empty = PathProvenance::default();
        let provenance = facts
            .get_ts_facts(&caller.file)
            .and_then(path_provenance)
            .unwrap_or(&empty);
        let argument = argument_path(provenance, caller.offset, index, member);
        let forwarded = member.and_then(|member| {
            let scalar = member_projection_requirement(provenance, caller.offset, index, member)?;
            let origin = argument_path(provenance, caller.offset, index, None)?;
            let atoms = origin
                .atoms()
                .iter()
                .map(|atom| {
                    if atom.param.is_none()
                        || atom.param_member.is_some()
                        || atom.param_default.is_some()
                    {
                        return None;
                    }
                    let mut atom = atom.clone();
                    atom.param_member = Some(member.to_owned());
                    atom.require_scalar |= scalar;
                    atom.param_default = default.map(|default| {
                        super::super::defaults::forward_default(
                            default,
                            index,
                            &atom,
                            caller.target_node.as_ref().and_then(|node| node.as_file()),
                        )
                    });
                    Some(atom)
                })
                .collect::<Option<Vec<_>>>()?;
            Some(PathOrigin::alternatives(atoms))
        });
        let argument = argument.or(forwarded.as_ref());
        let present = argument_present(provenance, caller.offset, index);
        let text = argument_text(provenance, caller.offset, index, member);
        let use_default = argument.is_none()
            && (argument_omitted(provenance, caller.offset, index)
                || member.is_some_and(|member| {
                    argument_missing_member(
                        provenance,
                        caller.offset,
                        index,
                        member,
                        default.is_some_and(|fallback| fallback.nullish),
                    )
                }))
            || argument.is_some_and(|argument| argument.nullish)
                && default.is_some_and(|fallback| fallback.nullish);
        if use_default && parents == 0 {
            if let Some(default) = default {
                let steps = self.fallback_steps(default, caller, parameter, facts, fixture_dirs);
                return steps
                    .into_iter()
                    .map(|step| {
                        if !present && matches!(&step, Step::Block(cause) if !matches!(cause.kind, CauseKind::ModulePattern | CauseKind::LinkedDirectory)) {
                            Step::Block(caller_cause(caller, ArgBlock::Omitted, text))
                        } else {
                            step
                        }
                    })
                    .collect();
            }
        }
        let glob = glob_site.is_some();
        if argument.is_none() {
            if let Some(observed) = unproven_argument(provenance, caller.offset, index) {
                if matches!(
                    classify_path(Some(observed), fixture_dirs, glob),
                    Verdict::Live(_)
                ) {
                    return vec![Step::Block(caller_cause(caller, ArgBlock::Live, text))];
                }
            }
        }
        let Some(argument) = argument else {
            return vec![Step::Block(caller_cause(
                caller,
                missing_block(present),
                text,
            ))];
        };
        argument
            .atoms()
            .iter()
            .map(|argument| {
                let mut argument = argument.clone();
                if require_exact && argument.inexact_components {
                    return Step::Block(caller_cause(caller, ArgBlock::Variable, text));
                }
                if parents > 0 {
                    if argument.anchor != PathAnchor::Temp
                        || argument.inexact_components
                        || argument.ambiguous_segments
                        || argument.dynamic
                        || !argument.root_tails.is_empty()
                        || argument.segments.len() < parents
                        || argument.segments.iter().any(|part| part == "..")
                    {
                        return Step::Block(caller_cause(caller, ArgBlock::Forwarded, text));
                    }
                    argument.segments.truncate(argument.segments.len() - parents);
                }
                let mut linked_argument = argument.clone();
                if glob_site.is_some() {
                    linked_argument.segments.extend(suffix.iter().cloned());
                }
                if linked(Some(&caller.file), &linked_argument) {
                    return Step::Block(Cause::new(CauseKind::LinkedDirectory, caller.file.clone(), caller.line, ""));
                }
                argument.relative |= relative;
                argument.require_scalar |= require_scalar && argument.value_kind != crate::codebase::ts_source::module_facts::arguments::PathValueKind::Scalar;
                // Following the parameter would discard the path transformation.
                let loses_pattern = glob && !provenance.literal_path_args.contains(&(caller.offset, index, member.map(str::to_owned)));
                let escaping_glob = loses_pattern
                    && argument.param.is_some()
                    && argument.segments.iter().any(|part| part == "..");
                let step = if escaping_glob {
                    let block = super::super::argument_step::suffix_block(&argument, true);
                    Step::Block(caller_cause(caller, block, text))
                } else {
                    self.argument_step(&argument, caller, facts, fixture_dirs, text, glob_site.map(|site| (site, caller.file.as_path()))).append_suffix(suffix)
                };
                if (require_exact || loses_pattern) && matches!(step, Step::Follow(..)) && !plain_parameter(&argument) {
                    let block = super::super::argument_step::suffix_block(&argument, loses_pattern);
                    return Step::Block(caller_cause(caller, block, text));
                }
                if !present && matches!(step, Step::Block(_)) {
                    Step::Block(caller_cause(caller, ArgBlock::Omitted, text))
                } else {
                    step
                }
            })
            .collect()
    }
}

pub(in super::super) fn caller_cause(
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
        caller.file.clone(),
        text.map_or(caller.line, |argument| argument.line),
        text.map_or("", |argument| argument.text.as_str()),
    )
    .with_property(text.and_then(|argument| argument.property.clone()))
}

pub(super) fn not_named(site: &ResolvedCallSite, origin: &PathOrigin) -> Cause {
    let line = origin.owner_line.unwrap_or(1);
    Cause::new(CauseKind::NotNamedFunction, site.file.clone(), line, "")
}
