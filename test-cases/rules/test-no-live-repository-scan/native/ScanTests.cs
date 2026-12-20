using System;
using System.IO;

public class ScanTests
{
    private string MakeOwned()
    {
        var dir = Path.Combine(Path.GetTempPath(), Guid.NewGuid().ToString());
        return dir;
    }

    public void Scans(string unknownRoot)
    {
        Directory.GetFiles(Environment.CurrentDirectory);
        Directory.GetFiles(Path.GetTempPath());
        Directory.GetFiles(Path.Combine(Path.GetTempPath(), Guid.NewGuid().ToString()));
        Directory.GetFiles(MakeOwned());
        Directory.GetFiles("fixtures/sample");
        Directory.GetFiles(Path.Combine("fixtures", "..", "src"));
        Directory.GetFiles(unknownRoot);
    }
}
