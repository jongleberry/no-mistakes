use super::super::provenance::{arg_block, classify_path, live_or_variable, ArgBlock, Verdict};
use super::parameter_cause::step::caller_cause;
use super::parameter_cause::Step;
use super::Owners;
use no_mistakes_core::codebase::dependencies::graph::{ResolvedCallSite, TsFactLookup};
use no_mistakes_core::codebase::ts_source::module_facts::arguments::{
    ArgumentText, PathAnchor, PathOrigin, PathValueKind,
};

impl Owners<'_> {
    pub(super) fn argument_step(
        &self,
        argument: &PathOrigin,
        caller: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        fixture_dirs: &[&str],
        text: Option<&ArgumentText>,
        glob: Option<(&ResolvedCallSite, &std::path::Path)>,
    ) -> Step {
        if argument.require_scalar
            && argument.value_kind != PathValueKind::Scalar
            && (argument.value_kind == PathValueKind::Mutable || argument.param.is_none())
        {
            return Step::Block(caller_cause(caller, ArgBlock::Variable, text));
        }
        if argument.relative && argument.environment().is_some() {
            return Step::Block(caller_cause(caller, ArgBlock::Variable, text));
        }
        if let Some(block) = arg_block(argument, fixture_dirs) {
            return Step::Block(caller_cause(caller, block, text));
        }
        if let Some(dir) = glob.and_then(|(site, file)| {
            super::super::provenance::module_pattern(
                argument,
                file,
                super::super::enumerators::uses_node_glob_syntax(site),
                &self.root,
            )
        }) {
            return Step::Block(super::cause::Cause::new(
                super::cause::CauseKind::ModulePattern,
                caller.file.to_path_buf(),
                caller.line,
                dir,
            ));
        }
        match classify_path(Some(argument), fixture_dirs, glob.is_some()) {
            Verdict::Allowed => return Step::Seed,
            Verdict::Unresolved(_)
                if glob.is_some()
                    && argument.anchor == PathAnchor::Temp
                    && argument.unsafe_node_glob_segments =>
            {
                return Step::Block(caller_cause(caller, ArgBlock::GlobSyntax, text));
            }
            Verdict::Live(_) if argument.param.is_none() && argument.environment().is_none() => {
                return Step::Block(caller_cause(caller, ArgBlock::Live, text));
            }
            _ => {}
        }
        if let Some((name, capture)) = argument.environment() {
            if let Some((write, directory)) = glob
                .and_then(|(site, _)| self.env.late_fixture(name, site))
                .and_then(|write| write.directory.as_ref().map(|directory| (write, directory)))
            {
                return Step::Block(super::cause::Cause::new(
                    super::cause::CauseKind::ModulePattern,
                    write.file.clone(),
                    write.line,
                    directory.clone(),
                ));
            }
            if !argument
                .root_tails
                .iter()
                .all(|tail| self.safe_suffix(tail, caller, facts, 0))
                || glob.is_some_and(|(site, _)| self.env.late_fixture(name, site).is_some())
                || !self.env_argument_owned(name, capture, caller, facts)
            {
                let block = live_or_variable(argument, fixture_dirs);
                return Step::Block(caller_cause(caller, block, text));
            }
            return Step::Seed;
        }
        let source = argument.param.zip(self.parameter_source(argument, caller));
        let Some((next_index, next)) = source else {
            return Step::Block(caller_cause(caller, ArgBlock::Forwarded, text));
        };
        Step::Follow(
            next,
            next_index,
            argument.param_member.clone(),
            caller_cause(caller, ArgBlock::Forwarded, text),
            argument.owner_line.unwrap_or(caller.line),
            argument.param_default.clone(),
            argument.relative,
            argument.require_scalar && argument.value_kind != PathValueKind::Scalar,
            argument.segments.clone(),
        )
    }
}

pub(super) fn suffix_block(argument: &PathOrigin, loses_pattern: bool) -> ArgBlock {
    if !loses_pattern {
        return ArgBlock::Forwarded;
    }
    // The unknown parameter prefix also sets unsafe_glob_segments on a simple join.
    // Only blame syntax when the suffix itself provides that evidence.
    if argument.raw_parent_steps || !simple_suffix(&argument.segments) {
        ArgBlock::GlobSyntax
    } else {
        ArgBlock::GlobSuffix
    }
}

fn simple_suffix(segments: &[String]) -> bool {
    let mut started = false;
    segments.iter().all(|part| {
        let leading = !started;
        started = true;
        PathOrigin::is_simple_glob(part)
            || !leading
                && part
                    .strip_prefix('!')
                    .is_some_and(PathOrigin::is_simple_glob)
    })
}

#[cfg(test)]
mod tests;
