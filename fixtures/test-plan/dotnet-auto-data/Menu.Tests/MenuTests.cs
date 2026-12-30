namespace Xunit {
    public sealed class FactAttribute : System.Attribute { }
}

public class MenuTests {
    [Xunit.Fact]
    public void ReadMenu() {
        System.IO.File.ReadAllText(System.IO.Path.Combine(System.AppContext.BaseDirectory, "large.json"));
    }
}
