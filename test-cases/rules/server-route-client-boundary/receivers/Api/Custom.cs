class Custom {
    CustomFactory Factory { get; }
    void Register(CustomRouter router) {
        this.Factory.CreateClient().GetAsync(url);
        router.MapGet(path, handler);
    }
}
