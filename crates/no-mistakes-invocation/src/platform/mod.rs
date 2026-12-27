//! OS-specific platform adapters behind OS-neutral interfaces.

pub mod fs;
pub mod path;
pub mod process_usage;
pub mod rerun;
pub mod stdio;

// Limit the allocator change to the measured Linux CLI target. Default-on keeps
// workspace feature unification identical across `cargo publish --dry-run`, while
// only the CLI executable registers a global allocator.
// The native test harness includes this module by path but has no CLI entry point.
#[cfg(all(feature = "cli-jemalloc", not(test)))]
#[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
pub use tikv_jemallocator::Jemalloc as CliAllocator;

#[cfg(all(feature = "cli-jemalloc", not(test)))]
#[cfg(not(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu")))]
pub use std::alloc::System as CliAllocator;
