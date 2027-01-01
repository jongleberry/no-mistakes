public class UsesInner {
    [Xunit.Fact] public void Check() { _ = Outer.Inner.ReadLimit() + Outer.Inner.Limit; }
}
