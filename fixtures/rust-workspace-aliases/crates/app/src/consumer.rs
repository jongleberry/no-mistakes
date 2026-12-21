use alias_core as core_local;
use alias_core::emit_tag;
use dup_primary::from_a;
use dup_secondary::from_b;

pub struct LocalWidget;

impl alias_core::Render for LocalWidget {
    fn render(&self) -> &'static str {
        alias_core::emit_tag!()
    }
}

pub fn check_formatter<T: alias_core::sub::Formatter>(item: &T) -> &'static str {
    item.format_value()
}

pub fn execute() -> &'static str {
    let _ = (from_a(), from_b());
    let _ = dup_ambig::from_a();
    let _ = unconfigured::hidden();
    let _ = excluded_pkg::ghost();
    let _ = emit_tag!();
    let _ = core_local::sub::format_label();
    "ok"
}

#[cfg(feature = "unproven")]
pub fn feature_gated() -> &'static str {
    "gated"
}
