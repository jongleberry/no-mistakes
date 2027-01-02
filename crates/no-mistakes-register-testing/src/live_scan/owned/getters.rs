use super::{parameters::Parameter, path_provenance, Owners};
use no_mistakes_core::codebase::dependencies::graph::{NodeId, ResolvedCallSite, TsFactLookup};
use no_mistakes_core::codebase::ts_source::module_facts::arguments::{
    PathAnchor, PathOrigin, PathProvenance, PathValueKind,
};

impl Owners<'_> {
    pub(super) fn temp_argument(
        &self,
        caller: &ResolvedCallSite,
        parameter: &Parameter<'_>,
        provenance: &PathProvenance,
        facts: &dyn TsFactLookup,
    ) -> Option<PathOrigin> {
        if provenance.getter_args.is_empty()
            || parameter.member.is_some()
            || parameter.relative
            || parameter.parents != 0
            || parameter.glob.is_some()
            || !parameter.suffix.is_empty()
            || provenance.dynamic_scope
        {
            return None;
        }
        let &offset = provenance
            .getter_args
            .get(&(caller.offset, parameter.index))?;
        let sites = self.graph.call_sites_in_file(&caller.file);
        let call = sites.get(sites.partition_point(|call| call.offset < offset))?;
        let target @ NodeId::Symbol {
            file,
            callable_id: Some(id),
            ..
        } = call.target_node.as_deref()?
        else {
            return None;
        };
        if call.offset != offset
            || call.has_unknown_target()
            || !call.alternatives().is_empty()
            || !self.parameter_proven(target)
            || self.closure_unknown(file)
        {
            return None;
        }
        let paths = path_provenance(facts.get_ts_facts(file)?)?;
        (paths.temp_getters.contains(&id.0) && !paths.dynamic_scope).then(|| PathOrigin {
            anchor: PathAnchor::Temp,
            value_kind: PathValueKind::Scalar,
            dynamic: false,
            temp_sites: vec![offset],
            ..PathOrigin::unknown()
        })
    }

    pub(super) fn getter_owned(
        &self,
        origin: &PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
    ) -> bool {
        if origin.segments.iter().any(|part| part == "..")
            || !origin
                .root_tails
                .iter()
                .all(|tail| self.safe_suffix(tail, site, facts, 0))
        {
            return false;
        }
        let Some(offset) = origin.getter else {
            return false;
        };
        let sites = self.graph.call_sites_in_file(&site.file);
        let index = sites.partition_point(|call| call.offset < offset);
        let Some(call) = sites.get(index).filter(|call| call.offset == offset) else {
            return false;
        };
        self.getter_call_owned(call, site, facts, origin.glob_cwd_len.is_none())
    }

    fn getter_call_owned(
        &self,
        call: &ResolvedCallSite,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        pattern: bool,
    ) -> bool {
        let Some(
            target @ NodeId::Symbol {
                file,
                callable_id: Some(id),
                ..
            },
        ) = call.target_node.as_deref()
        else {
            return false;
        };
        if !call.alternatives().is_empty()
            || !self.parameter_proven(target)
            || self.closure_unknown(file)
        {
            return false;
        }
        let Some(root) = facts
            .get_ts_facts(file)
            .and_then(path_provenance)
            .and_then(|paths| paths.env_getters.get(&id.0))
        else {
            return false;
        };
        !root.segments.iter().any(|part| part == "..")
            && root.environment().is_some_and(|(name, capture)| {
                !(pattern
                    && super::super::enumerators::is_glob(site)
                    && self.env.late_fixture(name, site).is_some())
                    && self.env_owned(name, capture, site, facts)
            })
    }
}

#[cfg(test)]
#[path = "getters/tests.rs"]
mod tests;
