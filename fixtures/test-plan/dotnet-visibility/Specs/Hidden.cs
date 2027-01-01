public class Hidden {
    private sealed class Session { public int Count => 1; public class Inner { } }
    class Implicit { }
    [Xunit.Fact] public void Check() { _ = new Session().Count; }
}
