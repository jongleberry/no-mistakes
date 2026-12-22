#![allow(non_snake_case)]

pub mod consumer;
pub mod ext_barrel_mod;
pub mod leaf;
pub mod mid;
pub mod override_src;
pub mod plat_barrel;
pub mod plat_unix;
pub mod plat_win;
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

// External use cases (std/core): prod cross-ns safety & test shadowing
pub fn Result() -> i32 { 15 }
pub fn ext_helper(_: i32) {}
pub fn ext_block(_: i32) {}

pub fn prod_entry() -> i32 { consumer::call_barrel_and_namespaces() }
