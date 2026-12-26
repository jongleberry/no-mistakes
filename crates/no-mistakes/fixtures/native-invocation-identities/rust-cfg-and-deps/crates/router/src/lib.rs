#[cfg(feature = "alt")]
#[path = "router_a.rs"]
pub mod router;
#[cfg(not(feature = "alt"))]
#[path = "router_b.rs"]
pub mod router;

pub fn dispatch() -> u8 {
    1
}
