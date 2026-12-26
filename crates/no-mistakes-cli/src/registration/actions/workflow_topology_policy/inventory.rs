use no_mistakes_core::codebase::ci_workflows::{
    secret_facts::{InventoryLocations, SecretDocuments},
    PreparedWorkflowTopologyInputs,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::codebase::workflow_topology::model::WorkflowTopology;
use no_mistakes_rules_actions::workflow_topology_policy::secret_inventory::InventoryFacts;
use std::ops::Deref;
use std::path::Path;

pub(super) struct PreparedInventory<'a> {
    pub(super) inputs: &'a PreparedWorkflowTopologyInputs,
    pub(super) sources: &'a SourceStore,
}

impl InventoryFacts for PreparedInventory<'_> {
    fn topology(&self) -> &WorkflowTopology {
        self.inputs.topology()
    }

    fn secret_documents(&self) -> &SecretDocuments {
        self.inputs.secret_documents(self.sources)
    }

    fn inventory_locations(&self, path: &Path) -> impl Deref<Target = Option<InventoryLocations>> {
        self.inputs.inventory_locations(path, self.sources)
    }
}
