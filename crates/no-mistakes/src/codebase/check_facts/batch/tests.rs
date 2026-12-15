use super::{BatchCheckFactRequest, FactDemand};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(in crate::codebase::check_facts) fn demands_by_path(
    requests: &[BatchCheckFactRequest],
) -> BTreeMap<PathBuf, Vec<FactDemand>> {
    super::demands_by_path(requests)
}
