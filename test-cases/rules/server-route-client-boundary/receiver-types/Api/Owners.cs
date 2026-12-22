namespace Api;
struct Box {
    static HttpClient shared;
    HttpClient client;
    void Run(Box other) {
        Box.shared.GetAsync(url);
        other.client.GetAsync(url);
    }
}
record struct Row {
    HttpClient client;
    void Run(Row other) => other.client.GetAsync(url);
}
interface IHandler {
    HttpClient client { get; }
    void Run(IHandler other) => other.client.GetAsync(url);
}
partial class Piece {
    void Run(Piece other) => other.client.GetAsync(url);
}
partial class Piece { HttpClient client; }
class Outer {
    struct Inner {
        static HttpClient client;
        void Run() => Inner.client.GetAsync(url);
    }
}
class Child : Parent {
    void Run() => this.client.GetAsync(url);
}
class Parent { protected HttpClient client; }
