//! The parameter-root walk. A failure names the caller or route that stopped it.
use super::cause::{missing_caller, Cause, CauseKind};
use super::parameters::Parameter;
use super::Owners;
use crate::codebase::dependencies::graph::{ResolvedCallSite, TsFactLookup};
use crate::codebase::ts_source::module_facts::arguments::PathOrigin;
use crate::fx::FxHashSet;

impl Owners<'_> {
    fn param_cause(
        &self,
        index: usize,
        origin: &PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        fixture_dirs: &[&str],
        require_exact: bool,
    ) -> Result<(), Cause> {
        let source = self
            .parameter_source(origin, site)
            .ok_or_else(|| step::not_named(site, origin))?;
        let start = source.clone();
        let declared = origin.owner_line.unwrap_or(1);
        let parents = origin
            .segments
            .iter()
            .take_while(|part| *part == "..")
            .count();
        let relative_glob = !require_exact
            && origin.glob_cwd_len.is_none()
            && super::parameters::plain_parameter(origin)
            && super::super::enumerators::uses_node_glob_syntax(site)
            && facts
                .get_ts_facts(&site.file)
                .and_then(super::path_provenance)
                .is_some_and(|paths| super::parameters::argument_omitted(paths, site.offset, 1));
        let mut pending = vec![(
            source,
            index,
            origin.param_member.clone(),
            declared,
            origin.param_default.clone(),
            origin.relative,
            parents,
            origin.require_scalar,
        )];
        let mut seen = FxHashSet::default();
        let mut seeded = false;
        let mut forwarded = None;
        let mut blocker = None;
        while let Some((source, index, member, line, default, relative, parents, require_scalar)) =
            pending.pop()
        {
            if !seen.insert((
                source.clone(),
                index,
                member.clone(),
                default.clone(),
                relative,
                parents,
                require_scalar,
            )) {
                continue;
            }
            let Some(module) = source.as_file() else {
                return Err(self.route_cause(&source, facts));
            };
            if self.closure_unknown(module) {
                return Err(self.route_for(&source, facts, Some(index)));
            }
            if !self.parameter_proven(&source) {
                let routed = self.route_for(&source, facts, Some(index));
                if routed.kind != CauseKind::CallersNotProven {
                    return Err(routed);
                }
            }
            if let Some(cause) = self.caller_blocked(&source, facts) {
                if cause.kind != CauseKind::CallersNotProven {
                    return Err(cause);
                }
                blocker.get_or_insert(cause);
            }
            let Some(callers) = self
                .callers
                .get(&source)
                .filter(|callers| !callers.is_empty())
            else {
                return Err(forwarded
                    .clone()
                    .unwrap_or_else(|| missing_caller(facts, &source, line)));
            };
            for caller in callers.iter().copied() {
                if relative_glob
                    && source == start
                    && member.is_none()
                    && fixture_pattern(caller, index, facts, fixture_dirs)
                {
                    seeded = true;
                    continue;
                }
                let steps = self.caller_steps(
                    caller,
                    Parameter {
                        index,
                        member: member.as_deref(),
                        default: default.as_ref(),
                        relative,
                        parents,
                        require_scalar,
                        glob: (!require_exact
                            && origin.glob_cwd_len.is_none()
                            && super::super::enumerators::is_glob(site)).then_some(site),
                        require_exact,
                    },
                    facts,
                    fixture_dirs,
                );
                for step in steps {
                    match step {
                        Step::Block(cause) => return Err(cause),
                        Step::Seed => seeded = true,
                        Step::Follow(
                            next,
                            next_index,
                            next_member,
                            cause,
                            next_line,
                            next_default,
                            next_relative,
                            next_scalar,
                        ) => {
                            forwarded = Some(cause);
                            pending.push((
                                next,
                                next_index,
                                next_member,
                                next_line,
                                next_default,
                                next_relative,
                                0,
                                next_scalar,
                            ));
                        }
                    }
                }
            }
        }
        if seeded {
            blocker.map_or(Ok(()), Err)
        } else {
            Err(forwarded.unwrap_or_else(|| missing_caller(facts, &start, declared)))
        }
    }
}

#[path = "parameter_step.rs"]
mod parameter_step;
pub(super) use parameter_step::Step;

#[path = "parameter_cause_step.rs"]
pub(super) mod step;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "parameter_cause/tests.rs"]
mod tests;

#[path = "parameter_ownership.rs"]
mod ownership;

fn fixture_pattern(
    caller: &ResolvedCallSite,
    index: usize,
    facts: &dyn TsFactLookup,
    fixture_dirs: &[&str],
) -> bool {
    let Some(path) = facts
        .get_ts_facts(&caller.file)
        .and_then(super::path_provenance)
        .filter(|p| p.literal_path_args.contains(&(caller.offset, index, None)))
        .and_then(|p| super::parameters::unproven_argument(p, caller.offset, index))
    else {
        return false;
    };
    // Check normalized components directly. A native Windows join inserts
    // separators that are not escapes in the individual literal arguments.
    !path.dynamic
        && !path.ambiguous_segments
        && !path.raw_parent_steps
        && path
            .segments
            .iter()
            .all(|part| !part.contains(':') && PathOrigin::is_simple_node_glob(part))
        && path
            .segments
            .iter()
            .take_while(|part| !part.contains(['*', '?']))
            .any(|part| fixture_dirs.contains(&part.as_str()))
}
