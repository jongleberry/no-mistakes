#[path = "django.rs"]
mod django;
pub(super) use django::{mount, read};

// Move local handlers out of the scope before linking imported routers.
pub(super) fn local_routes(scope: Option<&mut super::Names>) -> Vec<super::super::NativeRouteFact> {
    scope
        .map(|names| std::mem::take(&mut names.routes))
        .unwrap_or_default()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "python_http_tests.rs"]
mod tests;
