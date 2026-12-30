#[cfg(not(any(test, feature = "test-support")))]
macro_rules! record_call_path {
    () => {};
}

#[cfg(any(test, feature = "test-support"))]
#[macro_use]
#[path = "call_path_metrics_tests.rs"]
#[doc(hidden)]
pub mod call_path_metrics_tests;
