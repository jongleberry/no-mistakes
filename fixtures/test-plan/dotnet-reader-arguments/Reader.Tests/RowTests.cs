using System.IO;
using Xunit;

public class RowTests
{
    [Theory]
    [InlineData(1, "Row.xaml", false, "Other.xaml")]
    public void Check(int id, string page, bool enabled, string label)
    {
        var path = Path.Combine("Views", page);
        Assert.NotEmpty(File.ReadAllText(path));
    }
}
