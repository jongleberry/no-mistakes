using Xunit;

public class HelperTests
{
    private string ReadDefault(string page = "Views/Omitted.xaml") => Reader.Read(page);
    private string ReadSegments(params string[] parts) => Reader.Read(System.IO.Path.Combine(parts));

    [Fact]
    public void Check()
    {
        Assert.NotEmpty(Reader.Read(Paths.Locate("Direct.xaml")));
        Assert.NotEmpty(ReadDefault());
        Assert.NotEmpty(ReadSegments("Views", "Array.xaml"));
        Assert.NotEmpty(Wrapper.ReadPage("Nested.xaml"));
        Assert.NotEmpty(Reader.Read(label: "Views/Other.xaml", path: "Views/Named.xaml"));
    }
}
