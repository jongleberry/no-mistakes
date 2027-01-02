using System;
using System.IO;
using System.Linq;
using System.Runtime.CompilerServices;
using Xunit;

public sealed class BannerBindingTests
{
    [Theory]
    [InlineData("BannerPage.xaml")]
    public void DismissButtonIsBound(string page)
    {
        var xaml = ReadPage(page);
        Assert.Contains("OnDismissClicked", xaml, StringComparison.Ordinal);
    }

    private static string ReadPage(string file, [CallerFilePath] string sourceFile = "") =>
        File.ReadAllText(RepoPath(sourceFile, "App", "Pages", file));

    private static string RepoPath(string sourceFile, params string[] parts)
    {
        foreach (var start in new[] { Path.GetDirectoryName(sourceFile)!, Directory.GetCurrentDirectory() })
        {
            for (var directory = new DirectoryInfo(start); directory is not null; directory = directory.Parent)
            {
                var candidate = Path.Combine(new[] { directory.FullName }.Concat(parts).ToArray());
                if (File.Exists(candidate)) return candidate;
            }
        }
        throw new DirectoryNotFoundException();
    }
}
