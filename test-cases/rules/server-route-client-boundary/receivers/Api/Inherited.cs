class Inherited : Base {
    void Register(Dependencies deps) {
        var client = _factory.CreateClient();
        client.GetAsync(url);
    }
}
