#[cfg(unix)]
#[path = "branches/damaged.rs"]
mod alternatives;
#[cfg(windows)]
#[path = "branches/intact.rs"]
mod alternatives;

fn main() {}
