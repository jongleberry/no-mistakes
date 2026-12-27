use crate::api::crop;
use crate::api as facade;
use crate::nursery::plant;

pub fn run() {
    crop::sow();
    crate::api::crop::water();
    facade::crop::harvest();
    plant::unused();
    crate::orchard::plant::prune();
}
