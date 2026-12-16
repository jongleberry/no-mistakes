use serde_json::json as to_json;
use tokio::{select, time};

fn nested(items: &[i32], flag: bool) -> serde_json::Value {
    to_json!({
        "items": [
            {"even": if items.len() % 2 == 0 && flag { 1 } else { 0 }},
            [match items.first() { Some(first) => *first, None => 0 }]
        ],
        (if flag { "a" } else { "b" }): null
    })
}

async fn race(limit: u32) {
    select! {
        biased;
        value = first(), if limit > 0 => {
            if value > limit { stop(); }
        }
        _ = time::sleep(timeout()) => stop(),
        else => (),
    }
}
