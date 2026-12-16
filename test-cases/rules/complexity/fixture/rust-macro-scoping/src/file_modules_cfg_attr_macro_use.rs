use serde_json::json;

// Counterexample: a bare `#[macro_use]` leaks only the macros its file defines.
#[macro_use]
mod bare;

// Counterexample: a `cfg_attr` that never sets `macro_use` leaks nothing.
#[cfg_attr(test, allow(dead_code))]
mod plain;

fn json_after_bare_and_plain(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}

#[cfg_attr(feature = "macros", macro_use)]
mod conditional;

fn json_after_conditional_macro_use(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}
