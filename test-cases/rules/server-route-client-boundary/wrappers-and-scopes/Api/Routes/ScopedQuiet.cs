namespace Api;
class ScopedQuiet {
    async Task Run(Cache[] caches, string url) {
        using (var cache = new Cache()) {
            await cache.GetAsync(url);
        }
        await using (var cache = new Cache()) {
            await cache.PostAsync(url, null);
        }
        await using var scoped = new Cache();
        await scoped.DeleteAsync(url);
        foreach (Cache cache in caches) {
            await cache.PutAsync(url, null);
        }
    }
}
class Cache {
    public Task GetAsync(string url) => Task.CompletedTask;
    public Task PostAsync(string url, object? body) => Task.CompletedTask;
    public Task DeleteAsync(string url) => Task.CompletedTask;
    public Task PutAsync(string url, object? body) => Task.CompletedTask;
}
