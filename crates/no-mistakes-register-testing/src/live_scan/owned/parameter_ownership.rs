use super::super::super::provenance::{classify_scan, Verdict};
use super::super::cause::{Cause, CauseKind, Ownership};
use super::super::Owners;
use no_mistakes_core::codebase::dependencies::graph::{ResolvedCallSite, TsFactLookup};
use no_mistakes_core::codebase::ts_source::module_facts::arguments::{
    GlobArrayPattern, PathAnchor, PathOrigin, PathValueKind,
};

impl Owners<'_> {
    pub(in super::super::super) fn ownership(
        &self,
        origin: &PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        fixture_dirs: &[&str],
    ) -> Ownership {
        let proof = self.proof_ownership(origin, site, facts, fixture_dirs);
        if matches!(proof, Ownership::No) {
            if let Some(cause) = self.env_cause(origin, site, facts) {
                return Ownership::Environment(cause);
            }
        }
        proof
    }

    fn proof_ownership(
        &self,
        origin: &PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        fixture_dirs: &[&str],
    ) -> Ownership {
        if origin.require_scalar && origin.value_kind == PathValueKind::Mutable {
            return Ownership::No;
        }
        if !origin.alternatives.is_empty() {
            return self.alternative_ownership(origin, site, facts, fixture_dirs);
        }
        if origin.getter.is_some() {
            return if self.getter_owned(origin, site, facts) {
                Ownership::Yes
            } else {
                Ownership::No
            };
        }
        if let Some(index) = origin
            .param
            .filter(|_| origin.glob_array_pattern == GlobArrayPattern::Parameter)
        {
            return if self.glob_owned(index, origin, site, facts, fixture_dirs) {
                Ownership::Yes
            } else {
                Ownership::No
            };
        }
        let climbs = origin.segments.iter().any(|segment| segment == "..")
            && (origin.param.is_some()
                || origin.environment().is_some()
                || origin.anchor == PathAnchor::Temp);
        if climbs {
            if let Some(index) = origin.param.filter(|_| origin.environment().is_none()) {
                if origin.parameter_parent
                    && origin.root_tails.is_empty()
                    && self
                        .param_cause(index, origin, site, facts, fixture_dirs, None)
                        .is_ok()
                {
                    return Ownership::Yes;
                }
                return Ownership::Parameter(Cause::new(
                    CauseKind::ClimbsOut,
                    site.file.to_path_buf(),
                    site.line,
                    "",
                ));
            }
            return Ownership::No;
        }
        if origin.anchor == PathAnchor::Temp {
            return if origin
                .root_tails
                .iter()
                .all(|tail| self.safe_suffix(tail, site, facts, 0))
            {
                Ownership::Yes
            } else {
                Ownership::No
            };
        }
        match (origin.environment(), origin.param) {
            (Some(_), _) => {
                if origin
                    .root_tails
                    .iter()
                    .all(|tail| self.safe_suffix(tail, site, facts, 0))
                    && self.env_path_owned(origin, site, facts)
                {
                    Ownership::Yes
                } else {
                    Ownership::No
                }
            }
            (None, Some(index)) if self.glob_owned(index, origin, site, facts, fixture_dirs) => {
                Ownership::Yes
            }
            (None, Some(index)) => {
                match self.param_cause(index, origin, site, facts, fixture_dirs, None) {
                    Ok(()) => Ownership::Yes,
                    Err(cause) => Ownership::Parameter(cause),
                }
            }
            (None, None) => origin.reassigned_at.map_or(Ownership::No, |line| {
                Ownership::Parameter(Cause::new(
                    CauseKind::ReassignedParameter,
                    site.file.to_path_buf(),
                    line,
                    "",
                ))
            }),
        }
    }

    fn alternative_ownership(
        &self,
        origin: &PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        fixture_dirs: &[&str],
    ) -> Ownership {
        for atom in origin.atoms() {
            let mut atom = atom.clone();
            atom.require_scalar |= origin.require_scalar;
            if classify_scan(Some(&atom), site, fixture_dirs, &self.root) == Verdict::Allowed {
                continue;
            }
            let ownership = self.ownership(&atom, site, facts, fixture_dirs);
            if !matches!(ownership, Ownership::Yes) {
                return ownership;
            }
        }
        Ownership::Yes
    }
}

#[path = "glob_pattern.rs"]
pub(super) mod glob_pattern;
