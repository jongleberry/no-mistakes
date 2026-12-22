class Storage : BaseStorage {
    // No HttpClient or HTTP import in this file.
    Task<string> Read(string key) => Resources.GetStringAsync(key);
}
