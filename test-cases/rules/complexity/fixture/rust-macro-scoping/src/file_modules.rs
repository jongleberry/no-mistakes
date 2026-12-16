use serde_json::json;
use tokio::select;

fn json_before_modules(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}

async fn select_before_modules() {
    select! { _ = first() => (), _ = second() => () }
}

#[macro_use]
mod macros;

#[macro_use]
mod helpers;

fn json_after_select_only_module(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}

async fn select_after_macro_use_module() {
    select! { _ = first() => (), _ = second() => () }
}
