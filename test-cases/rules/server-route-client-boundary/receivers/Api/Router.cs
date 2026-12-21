class Router : Base {
    void Register(Dependencies deps) {
        App.MapGet(path, handler);
    }
}
