use super::super::provenance::ArgBlock;
use super::cause::{Cause, CauseKind};
use super::parameter_cause::step::caller_cause;
use super::parameter_cause::Step;
use super::parameters::{argument_text, plain_parameter, Parameter};
use super::path_provenance;
use super::Owners;
use crate::codebase::dependencies::graph::{NodeId, ResolvedCallSite, TsFactLookup};
use crate::codebase::ts_source::module_facts::arguments::{PathDefault, PathOrigin};

pub(super) fn forward_default(
    default: &PathDefault,
    index: usize,
    forwarded: &PathOrigin,
    file: Option<&std::path::Path>,
) -> PathDefault {
    fn remap(
        origin: &PathOrigin,
        index: usize,
        forwarded: &PathOrigin,
        file: Option<&std::path::Path>,
    ) -> PathOrigin {
        let mut origin = origin.clone();
        if let Some(parameter) = origin.param {
            if parameter != index {
                return PathOrigin::unknown();
            }
            origin.param = forwarded.param;
            origin.param_owner = forwarded.param_owner;
            origin.owner_line = forwarded.owner_line;
        }
        origin.alternatives = origin
            .alternatives
            .iter()
            .map(|atom| remap(atom, index, forwarded, file))
            .collect();
        origin.param_default = origin
            .param_default
            .as_ref()
            .map(|default| forward_default(default, index, forwarded, file));
        origin
    }
    PathDefault {
        defining_file: default
            .defining_file
            .clone()
            .or_else(|| file.map(ToOwned::to_owned)),
        value: Box::new(remap(&default.value, index, forwarded, file)),
        nullish: default.nullish,
    }
}

impl Owners<'_> {
    pub(super) fn fallback_steps(
        &self,
        default: &PathDefault,
        caller: &ResolvedCallSite,
        parameter: Parameter<'_>,
        facts: &dyn TsFactLookup,
        fixture_dirs: &[&str],
    ) -> Vec<Step> {
        let text = facts
            .get_ts_facts(&caller.file)
            .and_then(path_provenance)
            .and_then(|paths| {
                argument_text(paths, caller.offset, parameter.index, parameter.member)
            });
        default.value.atoms().iter().flat_map(|atom| {
            if parameter.require_exact && atom.inexact_components {
                return vec![Step::Block(caller_cause(caller, ArgBlock::Variable, text))];
            }
            let mut atom = atom.clone();
            atom.relative |= parameter.relative;
            atom.require_scalar |= parameter.require_scalar;
            if let Some(index) = atom.param {
                let same_owner = matches!(&caller.target_node,
                    Some(NodeId::Symbol { callable_id: Some(id), .. }) if Some(id.0) == atom.param_owner);
                if !same_owner
                    || atom.segments.iter().any(|part| part == "..")
                    || (parameter.require_exact && !plain_parameter(&atom))
                {
                    return vec![Step::Block(caller_cause(caller, ArgBlock::Forwarded, text))];
                }
                let mut nested_suffix = atom.segments.clone();
                nested_suffix.extend(parameter.suffix.iter().cloned());
                self.caller_steps(caller, Parameter { index, linked: parameter.linked, glob: parameter.glob, member: atom.param_member.as_deref(), default: atom.param_default.as_ref(), relative: atom.relative, parents: 0, require_exact: parameter.require_exact, require_scalar: atom.require_scalar, suffix: &nested_suffix }, facts, fixture_dirs)
            } else {
                let file = default.defining_file.as_deref().or_else(|| caller.target_node.as_ref().and_then(NodeId::as_file));
                let mut linked_atom = atom.clone();
                if parameter.glob.is_some() {
                    linked_atom.segments.extend(parameter.suffix.iter().cloned());
                }
                if (parameter.linked)(file, &linked_atom) {
                    return vec![Step::Block(Cause::new(CauseKind::LinkedDirectory, caller.file.clone(), caller.line, ""))];
                }
                vec![self.argument_step(&atom, caller, facts, fixture_dirs, text, parameter.glob.map(|site| (site, file.unwrap_or(&site.file)))).append_suffix(parameter.suffix)]
            }
        }).collect()
    }
}
