interface IReader<T, U> { void Run(); }
class Reader : IReader<int, string> {
    void IReader<int, string>.Run() {
        System.Console.WriteLine("run");
    }
}
