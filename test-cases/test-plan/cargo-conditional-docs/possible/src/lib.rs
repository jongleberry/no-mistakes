#![cfg_attr(all(doc, not(test), unix), allow(dead_code), cfg_attr(any(test, feature = "extra"), doc = "```rust\nassert!(true);\n```"))]
