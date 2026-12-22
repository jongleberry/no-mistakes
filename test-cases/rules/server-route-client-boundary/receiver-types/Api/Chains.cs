namespace Api;
class Handler {
    static HttpClient shared;
    HttpClient client;
    Handler next;
    void Run(WebApplication app, Handler other) {
        app.MapGet(path, List);
        this.next.client.GetAsync(url);
        (other).client.GetAsync(url);
        other.next.next.client.GetAsync(url);
        Api.Handler.shared.GetAsync(url);
        handlers.ForEach(h => h.client.GetAsync(url));
        handlers.ForEach((Handler h) => h.client.GetAsync(url));
    }
}
