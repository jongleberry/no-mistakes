class Property : Base {
    void Register(Dependencies deps) {
        this.Factory.CreateClient().GetAsync(url);
    }
}
