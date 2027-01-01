using System.IO;
using Xunit;

public class PriceTests {
    [Fact]
    public void Price() {
        using var stream = typeof(PriceTests).Assembly.GetManifestResourceStream("price.txt");
        using var reader = new StreamReader(stream);
        Assert.Equal("7", reader.ReadLine());
    }
}
