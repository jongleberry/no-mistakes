use super::super::cause::Cause;
use crate::codebase::dependencies::graph::{NodeId, ResolvedCallSite, TsFactLookup};
use crate::codebase::ts_source::module_facts::arguments::{PathDefault, PathOrigin};
use crate::fx::FxHashSet;

pub(in super::super) fn whole_pattern(require_exact: bool, origin: &PathOrigin) -> bool {
    !require_exact
        && origin.glob_cwd_len.is_none()
        && super::super::parameters::plain_parameter(origin)
}

pub(in super::super) fn relative_glob(
    whole_pattern: bool,
    site: &ResolvedCallSite,
    facts: &dyn TsFactLookup,
) -> bool {
    whole_pattern
        && super::super::super::enumerators::uses_node_glob_syntax(site)
        && facts
            .get_ts_facts(&site.file)
            .and_then(super::super::path_provenance)
            .is_some_and(|paths| super::super::parameters::argument_omitted(paths, site.offset, 1))
}

pub(in super::super) fn track_suffix(
    require_exact: bool,
    origin: &PathOrigin,
    site: &ResolvedCallSite,
) -> bool {
    require_exact
        || origin.glob_cwd_len.is_none() && super::super::super::enumerators::is_glob(site)
}

pub(in super::super) type Identity = (NodeId, usize, Option<String>);
pub(in super::super) type Key = (
    NodeId,
    usize,
    Option<String>,
    Option<PathDefault>,
    bool,
    usize,
    bool,
    Vec<String>,
);
pub(in super::super) type Seen = FxHashSet<(bool, Key)>;
pub(in super::super) type Trail = Vec<(Identity, Vec<String>)>;

pub(in super::super) enum FollowStep {
    Block(Cause),
    Seed,
    Pending(Pending, Cause),
    Repeat,
    Cycle(Cause),
}

pub(in super::super) struct Pending {
    pub(in super::super) source: NodeId,
    pub(in super::super) index: usize,
    pub(in super::super) member: Option<String>,
    pub(in super::super) line: u32,
    pub(in super::super) default: Option<PathDefault>,
    pub(in super::super) relative: bool,
    pub(in super::super) parents: usize,
    pub(in super::super) require_scalar: bool,
    pub(in super::super) suffix: Vec<String>,
    pub(in super::super) trail: Trail,
}

impl Pending {
    pub(in super::super) fn key(&self) -> Key {
        (
            self.source.clone(),
            self.index,
            self.member.clone(),
            self.default.clone(),
            self.relative,
            self.parents,
            self.require_scalar,
            self.suffix.clone(),
        )
    }

}

pub(in super::super) enum Step {
    Block(Cause),
    Seed,
    Follow(
        NodeId,
        usize,
        Option<String>,
        Cause,
        u32,
        Option<PathDefault>,
        bool,
        bool,
        Vec<String>,
    ),
}

impl Step {
    pub(in super::super) fn into_pending(
        self,
        trail: &[(Identity, Vec<String>)],
        track_suffix: bool,
        seen: &Seen,
    ) -> FollowStep {
        let (next, index, member, cause, line, default, relative, scalar, suffix) = match self {
            Step::Follow(
                next,
                index,
                member,
                cause,
                line,
                default,
                relative,
                scalar,
                suffix,
            ) => (
                next, index, member, cause, line, default, relative, scalar, suffix,
            ),
            Step::Block(cause) => return FollowStep::Block(cause),
            Step::Seed => return FollowStep::Seed,
        };
        let identity = (next.clone(), index, member.clone());
        let mut state = Pending {
            source: next,
            index,
            member,
            line,
            default,
            relative,
            parents: 0,
            require_scalar: scalar,
            suffix: if track_suffix { suffix } else { Vec::new() },
            trail: trail.to_vec(),
        };
        let key = state.key();
        if track_suffix {
            if seen.contains(&(false, key)) {
                return FollowStep::Repeat;
            }
            if trail
                .iter()
                .any(|(prior, suffix)| *prior == identity && *suffix != state.suffix)
            {
                return FollowStep::Cycle(cause);
            }
        }
        state.trail.push((identity, state.suffix.clone()));
        FollowStep::Pending(state, cause)
    }

    pub(in super::super) fn append_suffix_if(
        self,
        suffix: &[String],
        condition: bool,
    ) -> Self {
        if condition {
            self.append_suffix(suffix)
        } else {
            self
        }
    }

    pub(in super::super) fn append_suffix(self, suffix: &[String]) -> Self {
        let Step::Follow(
            next,
            index,
            member,
            cause,
            line,
            default,
            relative,
            scalar,
            mut forwarded,
        ) = self
        else {
            return self;
        };
        forwarded.extend(suffix.iter().cloned());
        Step::Follow(
            next, index, member, cause, line, default, relative, scalar, forwarded,
        )
    }
}
