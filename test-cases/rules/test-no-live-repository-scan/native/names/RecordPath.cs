using System.IO;

public record Case(string Path, string Expected);

public class RecordPathTests
{
    public void Scans()
    {
        Directory.GetFiles(Path.Combine(Directory.GetCurrentDirectory(), "src"));
    }
}
