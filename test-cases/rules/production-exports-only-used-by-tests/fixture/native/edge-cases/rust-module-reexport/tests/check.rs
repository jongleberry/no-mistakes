use garden::api::crop;
use garden::tools::plant;

#[test]
fn smoke() {
    plant::sow();
    plant::unused();
    crop::water();
    crop::harvest();
    crop::repot();
    crop::prune();
}
