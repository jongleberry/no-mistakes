use alias_core::sub::format_label;
use app_pkg::run;

#[test]
fn smoke_workspace_aliases() {
    assert_eq!(run(), "ok");
    assert_eq!(format_label(), "label");
}
