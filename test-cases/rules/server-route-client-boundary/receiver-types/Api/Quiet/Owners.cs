namespace Quiet;
struct Box {
    static Store shared;
    Store client;
    void Run(Box other) {
        Box.shared.GetAsync(url);
        other.client.GetAsync(url);
    }
}
record struct Row {
    Store client;
    void Run(Row other) => other.client.GetAsync(url);
}
interface IHandler {
    Store client { get; }
    void Run(IHandler other) => other.client.GetAsync(url);
}
partial class Piece {
    void Run(Piece other) => other.client.GetAsync(url);
}
partial class Piece { Store client; }
class Outer {
    struct Inner {
        static Store client;
        void Run() => Inner.client.GetAsync(url);
    }
}
class Child : Parent {
    void Run() => this.client.GetAsync(url);
}
class Parent { protected Store client; }
