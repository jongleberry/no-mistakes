#[allow(unused_macros)]
macro_rules! make_macro_target {
    () => {
        $crate::greeter::MacroOnlyTarget
    };
}

pub fn format_limit_label() -> String {
    use crate::greeter::*;
    let _a = format!("\n{FORMAT_ONLY_LIMIT} {}
{SECOND_LIMIT}", "{SAMPLE_LIMIT}");
    let _b = format!("\x7bHEX_ESCAPE_LIMIT} \u{7b}UNICODE_ESCAPE_LIMIT\u{7d}");
    let _c = format!("\
    \x7bCONTINUATION_LIMIT}");
    let _d = format!(r"{RAW_TEMPLATE_LIMIT}");
    let _e = format!("\x7b\x7bESCAPED_DOUBLE_BRACE}} \u{cafe}");
    format!("{_a}{_b}{_c}{_d}{_e}")
}
