use super::super::cause::Cause;
use crate::codebase::dependencies::graph::NodeId;
use crate::codebase::ts_source::module_facts::arguments::PathDefault;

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
