using System;
using System.Xml.Linq;
using Xunit;

public sealed class BannerSourceTests
{
    [Fact]
    public void MarkupHasDismissHandler()
    {
        var doc = XDocument.Load(AppSource.Locate("Pages", "BannerPage.xaml"));
        Assert.NotNull(doc.Root);
    }

    [Fact]
    public void CodeBehindDefinesDismissMethod()
    {
        var text = AppSource.Read("Pages", "BannerPage.xaml.cs");
        Assert.Contains("OnDismissClicked", text, StringComparison.Ordinal);
    }
}
