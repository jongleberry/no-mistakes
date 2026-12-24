using System.IO;

public static class Directory
{
    public static string[] GetFiles(string path) => new[] { path };
}

public class OwnClassTests
{
    public void Scans()
    {
        Directory.GetFiles(Environment.CurrentDirectory);
        System.IO.Directory.GetFiles(Environment.CurrentDirectory);
    }
}
