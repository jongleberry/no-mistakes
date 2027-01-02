namespace Example;
public partial class Container {
    private class Helper {
        public static int Calculate() => Limit;
        public static int Current => Limit;
        public const int Limit = 1;
    }
    private struct State { }
    private interface IWorker { }
    private enum Choice { First }
    private record Payload(int Value);
    private delegate void Notify();
    [Xunit.Fact] public void DefinesHelpers() { }
}
