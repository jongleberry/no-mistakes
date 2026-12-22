class Handler {
    private readonly HttpClient client = new();
    void Run(Handler other, string url) {
        other.client.GetAsync(url);
    }
    void Ignore(Store other, string url) {
        other.client.GetAsync(url);
    }
    void Resolve(string url) {
        var other = FindHandler();
        other.client.GetAsync(url);
    }
}
class Store {
    public Repository client;
}
