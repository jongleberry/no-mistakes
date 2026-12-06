//! Run the shared invocation unit tests on Windows.

#[cfg(windows)]
pub use no_mistakes_invocation::hooks;

#[cfg(windows)]
#[expect(
    dead_code,
    unused_imports,
    reason = "The native harness compiles production invocation modules while exercising only platform-specific adapters."
)]
#[path = "../src/invocation.rs"]
mod invocation;

#[cfg(windows)]
#[expect(
    dead_code,
    reason = "The native harness compiles production platform modules while exercising OS-specific adapters."
)]
#[path = "../src/platform/mod.rs"]
mod platform;

#[cfg(windows)]
#[path = "../src/test_support.rs"]
mod test_support;
