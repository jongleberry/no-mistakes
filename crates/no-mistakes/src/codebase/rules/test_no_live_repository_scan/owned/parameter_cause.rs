//! The parameter-root walk. A failure names the caller or route that stopped it.
use super::cause::{missing_caller, Cause, CauseKind};
use super::parameters::Parameter;
use super::Owners;
use crate::codebase::dependencies::graph::{ResolvedCallSite, TsFactLookup};
use crate::codebase::ts_source::module_facts::arguments::{ArgumentValue, PathOrigin};
use crate::fx::FxHashSet;

use ownership::glob_pattern::ForwardedGlob;

impl Owners<'_> {
    fn param_cause(
        &self,
        index: usize,
        origin: &PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        fixture_dirs: &[&str],
        glob: Option<&ForwardedGlob<'_>>,
    ) -> Result<(), Cause> {
        let require_exact = glob.is_some();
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
        let whole_pattern = !require_exact
            && origin.glob_cwd_len.is_none()
            && super::parameters::plain_parameter(origin);
        let relative_glob = whole_pattern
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
            origin.segments.clone(),
        )];
        // Pair the pattern and cwd only on the first edge. A recursive
        // follow must revisit that parameter with all callers available.
        let mut initial_call = glob.and_then(|g| g.paired);
        let mut seen = FxHashSet::default();
        let mut seeded = false;
        let mut forwarded = None;
        let mut blocker = None;
        while let Some(state) = pending.pop() {
            let paired = initial_call.take();
            if !seen.insert((paired.is_some(), state.clone())) {
                continue;
            }
            let (
                source,
                index,
                member,
                line,
                default,
                relative,
                parents,
                require_scalar,
                suffix,
            ) = state;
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
            let calls = paired
                .as_ref()
                .map_or(callers.as_slice(), std::slice::from_ref);
            for caller in calls.iter().copied() {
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
                        linked: &|file, path| {
                            // A whole pattern can name a link without opening it.
                            let literal = glob.map(|g| (&g.pattern, g.value)).or_else(|| {
                                (whole_pattern && !path.dynamic)
                                    .then_some((path, &ArgumentValue::Unknown))
                            });
                            !relative
                                && self.links.escapes_pattern(
                                    file.unwrap_or(&site.file),
                                    path,
                                    site,
                                    facts,
                                    literal,
                                )
                        },
                        index,
                        member: member.as_deref(),
                        default: default.as_ref(),
                        relative,
                        parents,
                        require_scalar,
                        glob: (!require_exact
                            && origin.glob_cwd_len.is_none()
                            && super::super::enumerators::is_glob(site))
                        .then_some(site),
                        require_exact,
                        suffix: &suffix,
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
                            next_suffix,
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
                                next_suffix,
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

mod fixture;
use fixture::fixture_pattern;
