mod common;

#[path = "custom/ext_helper.rs"]
mod ext_helper;

pub fn integration_test() {
    common::setup();
    ext_helper::helper();
}
