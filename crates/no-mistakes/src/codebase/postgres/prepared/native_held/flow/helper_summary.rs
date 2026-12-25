//! What a same-file helper does, as its callers see it.
use super::super::go::is_request;
use super::super::model::CallIr;
use super::package_io::PackageIo;
use super::state::ParamKey;
use super::summary_calls::extend_unique;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct HelperSummary {
    pub(super) pool_params: BTreeSet<ParamKey>,
    /// Those that a query may use through a variable of unknown value.
    pub(super) unproven_pools: BTreeSet<ParamKey>,
    pub(super) internal_pool_pairs: BTreeSet<(ParamKey, ParamKey)>,
    /// The modules of the Go requests, which are judged by what the helper does first.
    pub(super) request_modules: Vec<String>,
    pub(super) other_modules: Vec<String>,
    pub(super) package_io: PackageIo,
    pub(super) has_unresolved: bool,
}

impl HelperSummary {
    pub(super) fn note_external(&mut self, call: &CallIr) {
        let modules = if is_request(call) {
            &mut self.request_modules
        } else {
            &mut self.other_modules
        };
        extend_unique(modules, &call.external_modules);
    }

    pub(super) fn merge_from(&mut self, other: Self) {
        self.pool_params.extend(other.pool_params);
        self.unproven_pools.extend(other.unproven_pools);
        self.internal_pool_pairs.extend(other.internal_pool_pairs);
        extend_unique(&mut self.request_modules, &other.request_modules);
        extend_unique(&mut self.other_modules, &other.other_modules);
        self.package_io.extend(other.package_io);
        self.has_unresolved |= other.has_unresolved;
    }
}
