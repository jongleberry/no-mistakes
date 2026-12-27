use garden::api::crop;
use garden::tools::plant;

#[test]
fn smoke() {
    plant::sow();
    plant::unused();
    plant::grow();
    plant::pick();
    plant::feed();
    plant::shade();
    plant::trim();
    plant::default();
    crop::water();
    crop::graft();
    garden::backup::plant::default();
    crop::harvest();
    crop::repot();
    crop::prune();
}
