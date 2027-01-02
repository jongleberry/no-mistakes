using System.Collections.Generic;
using System.IO;
using System.Xml.Linq;
using Fixtures;
using Xunit;

public class ReaderTests
{
    static StreamReader Open(string path) => new StreamReader(File.OpenRead(path));
    static XDocument Parse(string path) => XDocument.Load(new StreamReader(path));

    static string Join(string path) => path;
    static string Join(string folder, string file) => Path.Combine(folder, file);
    static string Local(string name) => File.ReadAllText(Join("data", name));
    static string Remote(string name) => File.ReadAllText(Paths.Locate("data", name));

    static string FromLists(string[] folders, string[] files)
    {
        var parts = new List<string> { "data" };
        foreach (var folder in folders) parts.Add(folder);
        foreach (var file in files) parts.Add(file);
        var full = Path.Combine(parts.ToArray());
        return File.ReadAllText(full);
    }

    [Fact]
    public void ReadsFixtures()
    {
        using var stream = Open("data/stream.json");
        Parse("data/doc.xml");
        Local("local.json");
        Remote("remote.json");
        FromLists(new[] { "one" }, new[] { "two.json" });
        File.ReadAllText("data/direct.json");
    }
}
