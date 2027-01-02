use super::{Confidence, ImpactEdgeDetail, PlanArgs, ResourceCallSite, TestPlan, Warning};
use no_mistakes::codebase::dependencies::graph::{queue_job_label, DepGraph, EdgeKind, NodeId};
use std::collections::HashMap;
use std::path::Path;

pub mod dotnet_warnings;
pub mod junit_settings;
pub mod size;
pub mod threshold;
pub use threshold::FullSuiteThreshold;

pub type ReachableTestPaths = Vec<(NodeId, Vec<EdgeKind>)>;
pub type PathParents = HashMap<NodeId, (NodeId, EdgeKind)>;

pub fn relative_path(root: &Path, absolute: &Path) -> String {
    no_mistakes::codebase::ts_source::relative_slash_path(root, absolute)
}

pub fn path_confidence(edges: &[EdgeKind]) -> Confidence {
    let mut conf = Confidence::High;
    for edge in edges {
        match edge {
            EdgeKind::HttpCall
            | EdgeKind::ProcessSpawn
            | EdgeKind::UnreadableLaunch
            | EdgeKind::QueueEnqueue
            | EdgeKind::QueueWorker
            | EdgeKind::RouteRef
            | EdgeKind::Layout
            | EdgeKind::RouteTest
            | EdgeKind::Selector
            | EdgeKind::AssetImport
            | EdgeKind::ReactRender
            | EdgeKind::PackageDependency
            | EdgeKind::SwiftPackageDependency
            | EdgeKind::TerraformReference
            | EdgeKind::TerraformModuleRef
            | EdgeKind::TerraformOutputRef => return Confidence::Low,
            EdgeKind::DynamicImport
            | EdgeKind::ConditionalDynamicImport
            | EdgeKind::ConditionalRequire => {
                conf = Confidence::Medium;
            }
            _ => {}
        }
    }
    conf
}

include!("impact_reason_label.rs");
include!("plan_node_names.rs");
include!("plan_resource_details.rs");
