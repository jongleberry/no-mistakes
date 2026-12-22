class Handler {
    private readonly HttpClient client = new();
    void Run(string url) {
        var other = FindHandler();
        other.client.GetAsync(url); // no-mistakes-disable-line server-route-client-boundary
    }
}
