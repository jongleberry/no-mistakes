using System;
using Xunit;

public sealed class OtherSourceTests
{
    [Fact]
    public void OtherPageLoads()
    {
        var text = AppSource.Read("Pages", "OtherPage.xaml");
        Assert.Contains("ContentPage", text, StringComparison.Ordinal);
    }
}
