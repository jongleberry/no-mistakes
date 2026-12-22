namespace Quiet;
class Handler {
    static Store shared;
    Store client;
    Handler next;
    void Run(WebApplication app, Handler other) {
        app.MapGet(path, List);
        this.next.client.GetAsync(url);
        (other).client.GetAsync(url);
        other.next.next.client.GetAsync(url);
        Quiet.Handler.shared.GetAsync(url);
        handlers.ForEach((Handler h) => h.client.GetAsync(url));
        handlers.ForEach((Handler h) => h.next.client.GetAsync(url));
    }
}
