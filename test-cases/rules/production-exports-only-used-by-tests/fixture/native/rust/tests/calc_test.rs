use ledger_core::calc::{
    platform_hook, prod_used, suppressed_seam, test_only_helper, used_in_file_only,
};
use ledger_core::entry::abi_entry;
use ledger_core::reexported_test_only;

#[test]
fn covers_exports() {
    let _ = test_only_helper()
        + reexported_test_only()
        + prod_used()
        + used_in_file_only()
        + platform_hook()
        + suppressed_seam()
        + abi_entry();
}
