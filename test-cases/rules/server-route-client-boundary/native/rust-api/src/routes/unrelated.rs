pub struct LocalCache;

impl LocalCache {
    pub fn get(&self, _key: &str) {}
}

pub fn read_cache(cache: &LocalCache) {
    cache.get("/api/users");
}
