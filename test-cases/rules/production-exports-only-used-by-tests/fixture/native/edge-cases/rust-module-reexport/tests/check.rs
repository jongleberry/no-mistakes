use garden::api::crop;
use garden::tools::plant;

#[test]
fn smoke() {
    plant::sow();
    plant::unused();
    plant::grow();
    plant::trim();
    plant::default();
    crop::water();
    crop::harvest();
    crop::repot();
    crop::prune();
}
