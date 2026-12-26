//! OS-specific platform adapters behind OS-neutral interfaces.

pub mod fs;
pub mod path;
pub mod process_usage;
pub mod rerun;
pub mod stdio;

// Limit the allocator change to the measured Linux CLI target. No library
// registers a global allocator, even when Cargo unifies workspace features.
#[cfg(feature = "cli-jemalloc")]
#[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
pub use tikv_jemallocator::Jemalloc as CliAllocator;

#[cfg(feature = "cli-jemalloc")]
#[cfg(not(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu")))]
pub use std::alloc::System as CliAllocator;
