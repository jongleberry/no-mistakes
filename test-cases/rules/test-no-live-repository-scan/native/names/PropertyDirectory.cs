using System.IO;

public class Entry { public string Directory { get; set; } }

public class PropertyDirectoryTests
{
    public void Scans() { Directory.GetFiles(Environment.CurrentDirectory); }
}
