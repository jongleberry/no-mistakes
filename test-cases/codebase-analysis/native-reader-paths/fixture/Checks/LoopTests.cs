using System.Collections.Generic;
using System.IO;
using Xunit;

public class LoopTests
{
    [Theory]
    [InlineData("nested")]
    [InlineData("flat")]
    public void Reads(string mode)
    {
        var parts = new List<string> { "data" };
        var dirs = new[] { "sub" };
        var pending = true;
        while (pending)
        {
            pending = false;
            try
            {
                switch (mode)
                {
                    case "nested":
                        foreach (var dir in dirs)
                        {
                            if (dir.Length == 0) return;
                            parts.Add(dir);
                        }
                        break;
                }
            }
            catch (IOException) { break; }
        }
        var root = Path.Combine(parts.ToArray());
        File.ReadAllText(Path.Combine(root, "loop.json"));
    }
}
