#[allow(unused_macros)]
macro_rules! make_macro_target {
    () => {
        $crate::greeter::MacroOnlyTarget
    };
}

pub fn format_limit_label() -> String {
    use crate::greeter::*;
    format!("\n{FORMAT_ONLY_LIMIT} {}
{SECOND_LIMIT}", "{SAMPLE_LIMIT}")
}
