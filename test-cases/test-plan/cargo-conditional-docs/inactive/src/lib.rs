#![cfg_attr(any(test, not(doctest), not(doc)), doc = include_str!("../README.md"))]
#![cfg_attr(all(unix, not(doctest)), doc = "```rust\nassert!(true);\n```")]
#![cfg_attr(any(), doc = include_str!(env!("UNUSED")))]
#![cfg_attr(false, doc = "```rust\nassert!(true);\n```")]
