#[cfg(unix)]
#[path = "router_a.rs"]
pub mod router;
#[cfg(not(unix))]
#[path = "router_b.rs"]
pub mod router;

pub fn dispatch() -> u8 {
    1
}
