#![allow(non_snake_case)]

pub mod consumer;
pub mod leaf;
pub mod mid;
pub mod override_src;
pub mod top;

// Guarded match arm cases
pub fn guard_prod_in_guard() -> bool { true }
pub fn guard_prod_in_body() -> i32 { 5 }
pub fn guard_prod_unshadowed() -> bool { true }
pub fn guard_test_shadowed() -> bool { true }

// Namespace cases
pub fn ns_fn_vs_mod() -> i32 { 10 }
pub struct NsStructVsFn { pub v: i32 }
pub fn NsUnitShadowed() -> i32 { 11 }
pub fn NsTupleShadowed(x: i32) -> i32 { x }
pub fn ns_fn_vs_use_mod() -> i32 { 12 }
pub fn NsUseUnitShadowed() -> i32 { 13 }
pub fn ns_fn_vs_macro() -> i32 { 14 }
pub fn prod_entry() -> i32 { consumer::call_barrel_and_namespaces() }
