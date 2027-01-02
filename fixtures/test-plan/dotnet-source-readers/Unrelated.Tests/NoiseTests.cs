using System;
using System.IO;
using Xunit;

public sealed class NoiseTests
{
    [Fact]
    public void PlainMentionAndTempReadAreIgnored()
    {
        var text = "App/Pages/BannerPage.xaml";
        Assert.Contains("BannerPage.xaml", text, StringComparison.Ordinal);
        var temp = File.ReadAllText(Path.Combine(Path.GetTempPath(), "App", "Pages", "BannerPage.xaml"));
        Assert.NotEmpty(temp);
    }
}
