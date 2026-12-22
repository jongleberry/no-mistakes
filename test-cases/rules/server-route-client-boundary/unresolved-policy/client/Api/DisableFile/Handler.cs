// no-mistakes-disable-file server-route-client-boundary
class Handler {
    private readonly HttpClient client = new();
    void Run(string url) {
        var other = FindHandler();
        other.client.GetAsync(url);
    }
}
