namespace Example;
public partial class Container<T> {
    [Xunit.Fact] public void UsesOtherHelper() { _ = Helper.Calculate(); }
}
