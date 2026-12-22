class Nested : Base {
    void Register(Dependencies deps) {
        deps.Factory.CreateClient().GetAsync(url);
    }
}
