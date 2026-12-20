struct LocalCache {
    func get(_ key: String) -> String { key }
}

func readCache(_ cache: LocalCache) -> String {
    cache.get("/api/items")
}
