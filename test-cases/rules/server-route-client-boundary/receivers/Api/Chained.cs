class Chained : Base {
    void Register(Dependencies deps) {
        _factory.CreateClient().GetAsync(url);
    }
}
