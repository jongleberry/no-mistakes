public class Caller {
    public void Method() { Foo.Go(); }
    public void Construct() { _ = new Widget(); }
    public void Alias() { Choice.Run(); }
    public void Imported() { Run(); }
    public void Invoke(Receiver item) { item.Read(); }
}
