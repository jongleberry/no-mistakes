#[path = "helper.rs"]
mod helper;

use self::first as second;
use self::second as first;

#[test]
fn cycles_do_not_supply_subject_evidence() {
    let _ = first::VALUE;
    let _ = crate::helper::VALUE;
}
