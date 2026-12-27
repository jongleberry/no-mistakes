#[path = "django.rs"]
mod django;
pub(super) use django::{mount, read};

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "python_http_tests.rs"]
mod tests;
