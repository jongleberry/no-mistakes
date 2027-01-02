using System.Collections.Generic;
using System.IO;
using Xunit;

public class ExtraTests
{
    static string Read(bool nested, string[] dirs)
    {
        var parts = new List<string> { "data" };
        if (nested) foreach (var dir in dirs) parts.Add(dir);
        var root = Path.Combine(parts.ToArray());
        return File.ReadAllText(Path.Combine(root, "fallback.json"));
    }

    [Fact] public void Reads() { Read(false, new[] { "sub" }); }
}
